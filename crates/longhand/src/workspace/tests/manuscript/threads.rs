//! Exercise the shared filter, selection, and editing paths through the graph in the workspace.

use super::{
    BinderRef, ManuscriptView, Modifiers, MouseButton, Novel, TestAppContext, UiStateStore, init, open, point, scene,
    slug,
};

const ARRIVAL: &str = "thread-node-the-inheritance-untitled-scene";
const LANTERN: &str = "thread-node-smuggling-ring-the-lantern";
const SUMMER: &str = "thread-node-the-inheritance-the-summer-house";
const FIRST: &str = "lane-thread-the-inheritance";
const SECOND: &str = "lane-thread-smuggling-ring";

fn sample(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::sample::create(&dir.path().join("Harbour")).unwrap();
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    cx.simulate_resize(gpui::size(gpui::px(1450.), gpui::px(780.)));
    let mut book = Novel { _dir: dir, workspace, cx };
    // These graph tests use scenes across chapters. Enter from the project root.
    book.click("binder-group:manuscript");
    book.keys("ctrl-alt-v g");
    book
}

#[gpui::test]
fn scoped_threads_commands_follow_the_selection_without_changing_scope(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;

    let mut book = sample(cx);
    // GPUI only delivers the binder and pane focus events in an active window.
    book.cx.update(|window, _| window.activate_window());
    book.cx.run_until_parked();
    let letter = scene("the-letter");
    book.workspace.update_in(book.cx, |ws, window, cx| ws.open_item(letter.clone(), true, window, cx));
    book.keys("ctrl-alt-v g");
    let chapter = BinderRef::Section(slug("the-return"));
    assert_eq!(book.at(), (Some(chapter.clone()), Some(letter.clone()), Some(letter.clone())));
    assert_eq!(book.workspace.read_with(book.cx, |ws, cx| ws.command_row(cx)), Some(letter.id()));
    book.keys("f2");
    assert!(book.cx.update(|w, cx| w.has_active_dialog(cx)));
    book.keys("escape");
    book.click("thread-node-the-inheritance-the-letter");
    assert_eq!(book.selected(), Some(letter.clone()));
    // Threads exposes Delete… as a command, without a bare Delete binding.
    book.cx.dispatch_action(crate::workspace::DeleteItem);
    book.cx.run_until_parked();
    assert!(book.cx.update(|w, cx| w.has_active_dialog(cx)));
    book.keys("escape");
    assert_eq!(book.at().0, Some(chapter));
    book.keys("ctrl-1 ctrl-f");
    book.type_text("zzzzzzzz");
    assert_eq!(book.at().2, None);
    book.keys("ctrl-2");
    assert_eq!(book.selected(), Some(letter));
    book.keys("m");
    assert_eq!(book.selected(), Some(BinderRef::Event(slug("mara-reads-the-letter"))));
    book.click(FIRST);
    assert_eq!(book.selected(), Some(BinderRef::Thread(slug("the-inheritance"))));
}

#[gpui::test]
fn entering_threads_keeps_inspector_visibility(cx: &mut TestAppContext) {
    let mut book = sample(cx);
    book.keys("ctrl-alt-v o");
    for shown in [true, false] {
        book.workspace.update_in(book.cx, |ws, window, cx| ws.set_inspector_shown(shown, window, cx));
        book.keys("ctrl-alt-v g");
        assert_eq!(book.drawn("inspector-hide"), shown);
        book.keys("ctrl-alt-v o");
    }
}

#[gpui::test]
fn display_choices_follow_the_mode_and_survive_switching_views(cx: &mut TestAppContext) {
    let mut book = sample(cx);
    let state = |book: &mut Novel<'_>| {
        book.workspace.read_with(book.cx, |ws, cx| ws.manuscript().unwrap().view_state(cx))
    };
    book.click(ARRIVAL);
    book.click("thread-display");
    assert!(book.drawn("planning-choice-Compact"));
    assert!(!book.drawn("planning-choice-To scale"));
    book.click("planning-choice-Cards");
    book.keys("down down enter escape");
    assert_eq!(book.at().1, Some(scene("untitled-scene")));
    assert_eq!(state(&mut book)["display"]["detail"].as_str(), Some("cards"));
    assert_eq!(state(&mut book)["display"]["words"].as_bool(), Some(true));

    book.keys("m");
    assert!(!book.drawn("filter-missing"));
    assert!(!book.drawn("thread-graph-zoom-fit"));
    book.click("thread-display");
    assert!(!book.drawn("planning-choice-Cards"));
    book.type_text("scale");
    book.keys("enter escape");
    assert!(book.drawn("thread-graph-zoom-fit"));
    book.click("thread-graph-zoom-in");
    book.keys("m");
    assert_eq!(state(&mut book)["mode"].as_str(), Some("manuscript"));
    book.keys("ctrl-alt-v o ctrl-alt-v g");
    let restored = state(&mut book);
    assert_eq!(restored["display"]["detail"].as_str(), Some("cards"));
    assert_eq!(restored["display"]["words"].as_bool(), Some(true));
    assert_eq!(restored["spacing"].as_str(), Some("scale"));
    assert!(!book.drawn("thread-graph-zoom-fit"));
    book.keys("m s");
    assert!(!book.drawn("thread-graph-zoom-fit"));
}

#[gpui::test]
fn filters_and_display_wrap_inside_a_narrow_threads_pane(cx: &mut TestAppContext) {
    let mut book = sample(cx);
    book.cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(640.)));
    book.workspace.update_in(book.cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    book.cx.run_until_parked();
    let display = book.cx.debug_bounds("thread-display").unwrap();
    let filters = book.cx.debug_bounds("filter-missing").unwrap();
    let mode = book.cx.debug_bounds("thread-graph-mode-events").unwrap();
    assert!(display.top() > mode.bottom());
    assert!(display.top() >= filters.bottom() || display.left() >= filters.right());
    assert!(display.right() < book.cx.debug_bounds("inspector-hide").unwrap().left());
    book.click("thread-display");
    assert!(book.drawn("planning-choice-Overview"));
    book.keys("escape");
    book.click("thread-lanes");
    assert!(book.drawn("planning-choice-Reset lane layout"));
    assert!(!book.drawn("planning-choice-Overview"));
}

#[gpui::test]
fn filters_leave_the_full_space_and_can_be_cleared_in_threads(cx: &mut TestAppContext) {
    let mut book = sample(cx);
    book.keys("=");
    let before = book.cx.debug_bounds(SUMMER).unwrap();
    assert!(book.drawn(LANTERN));
    book.click("filter-thread");
    book.type_text("inheritance");
    book.keys("enter escape");
    assert!(book.drawn("planning-matches-4"));
    assert!(!book.drawn(LANTERN));
    assert_eq!(book.cx.debug_bounds(SUMMER).unwrap().center().x, before.center().x);
    book.keys("ctrl-alt-v o");
    assert!(book.drawn("planning-matches-4"));
    book.keys("ctrl-alt-v g");
    book.click("clear-filters");
    assert!(book.drawn(LANTERN));
    book.open_first_filter();
    book.keys("escape");
    book.click("filter-missing");
    assert!(book.drawn("planning-matches-0"));
    book.keys("shift-f");
    assert!(book.drawn(LANTERN));
}

#[gpui::test]
fn selecting_a_scene_follows_its_event_and_back(cx: &mut TestAppContext) {
    let mut book = sample(cx);
    book.click(SUMMER);
    assert_eq!(book.at().1, Some(scene("the-summer-house")));
    book.keys("m");
    assert_eq!(book.at().1, Some(BinderRef::Event(slug("the-affair"))));
    book.keys("s m");
    assert_eq!(book.at().1, Some(scene("the-summer-house")));
    book.click(ARRIVAL);
    book.keys("m");
    assert_eq!(book.at().1, Some(BinderRef::Event(slug("mara-arrives"))));
    assert!(book.drawn("thread-graph-zoom-fit"));
    book.keys("m left");
    let panel = book.cx.debug_bounds("thread-pacing").unwrap();
    let summary = book.cx.debug_bounds("thread-summary").unwrap();
    let details = book.cx.debug_bounds("thread-distances").unwrap();
    assert!(summary.size.height >= gpui::px(12.));
    assert!(details.size.height >= gpui::px(12.));
    assert!(summary.bottom() <= details.top());
    assert!(details.bottom() <= panel.bottom());
    book.keys("space");
    book.type_text("open in outline");
    book.keys("enter");
    assert_eq!(book.at().0, Some(BinderRef::Manuscript(ManuscriptView::Outline)));
    assert!(book.drawn("planning-matches-4"));
}

#[gpui::test]
fn empty_cells_and_dragging_change_only_membership(cx: &mut TestAppContext) {
    let mut book = sample(cx);
    let order = book.order();
    let a = book.cx.debug_bounds(ARRIVAL).unwrap().center();
    let b = book.cx.debug_bounds(LANTERN).unwrap().center();
    book.cx.simulate_click(point(b.x, a.y), Modifiers::none());
    book.cx.run_until_parked();
    let added = "thread-node-the-inheritance-the-lantern";
    assert!(book.drawn(added));
    assert_eq!(book.meta("the-lantern").threads, [slug("smuggling-ring"), slug("the-inheritance")]);
    book.click(added);
    book.keys("space");
    book.type_text("remove from thread");
    book.keys("enter");
    assert_eq!(book.meta("the-lantern").threads, [slug("smuggling-ring")]);
    let from = book.cx.debug_bounds(SUMMER).unwrap().center();
    let to = point(from.x, b.y);
    book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert_eq!(book.meta("the-summer-house").threads, [slug("the-inheritance"), slug("smuggling-ring")]);
    assert_eq!(book.order(), order);
}

#[gpui::test]
fn lane_controls_preserve_selection_and_manuscript_order(cx: &mut TestAppContext) {
    let mut book = sample(cx);
    let order = book.order();
    book.click(SECOND);
    book.keys("p");
    assert!(book.cx.debug_bounds(SECOND).unwrap().top() < book.cx.debug_bounds(FIRST).unwrap().top());
    book.keys("o");
    assert!(!book.drawn(FIRST));
    book.keys("o p alt-up");
    assert!(book.cx.debug_bounds(SECOND).unwrap().top() < book.cx.debug_bounds(FIRST).unwrap().top());
    assert_eq!(book.at().1, Some(BinderRef::Thread(slug("smuggling-ring"))));
    let start = book.cx.debug_bounds(SECOND).unwrap().center();
    let end = book.cx.debug_bounds(FIRST).unwrap().center();
    book.cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert!(book.cx.debug_bounds(FIRST).unwrap().top() < book.cx.debug_bounds(SECOND).unwrap().top());
    assert_eq!(book.order(), order);
}
