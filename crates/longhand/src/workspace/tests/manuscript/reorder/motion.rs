//! Drag the planning views on the GPUI test clock and check intermediate geometry.

use std::time::Duration;

use gpui::{Pixels, Point, ScrollDelta, ScrollEvent};

use super::*;

fn frame(book: &mut Novel<'_>, elapsed_ms: u64) {
    book.cx.executor().advance_clock(Duration::from_millis(elapsed_ms));
    book.cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
    book.cx.run_until_parked();
}

fn drag_from(book: &mut Novel<'_>, selector: &'static str) {
    let from = book.cx.debug_bounds(selector).unwrap().center();
    book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    move_to(book, from + point(px(6.), px(0.)));
}

fn move_to(book: &mut Novel<'_>, to: Point<Pixels>) {
    book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
}

fn reduced_motion(book: &mut Novel<'_>, reduced: bool) {
    book.cx.update(|window, cx| {
        cx.set_reduce_motion(reduced);
        window.refresh();
    });
    frame(book, 0);
}

#[gpui::test]
fn corkboard_gap_eases_and_keeps_the_logical_hit_area(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    reduced_motion(&mut book, false);
    let leading = book.cx.debug_bounds("card-section-a").unwrap();
    let trailing = book.cx.debug_bounds("card-q").unwrap();
    let to = point(trailing.left() + px(1.), trailing.center().y);
    drag_from(&mut book, "card-r");
    move_to(&mut book, to);
    let line = book.cx.debug_bounds("board-drop-line").unwrap();
    assert_eq!(book.cx.debug_bounds("card-q"), Some(trailing));
    frame(&mut book, 24);
    let middle = book.cx.debug_bounds("card-q").unwrap();
    assert!(middle.left() > trailing.left());
    move_to(&mut book, to);
    assert_eq!(book.cx.debug_bounds("card-q"), Some(middle));
    let leading_middle = book.cx.debug_bounds("card-section-a").unwrap();
    move_to(&mut book, point(leading.left() + px(1.), leading.center().y));
    assert_eq!(book.cx.debug_bounds("card-section-a"), Some(leading_middle));
    assert_eq!(book.cx.debug_bounds("card-q"), Some(middle));
    frame(&mut book, 30);
    assert!(book.cx.debug_bounds("card-section-a").unwrap().left() > leading_middle.left());
    assert!(book.cx.debug_bounds("card-q").unwrap().left() < middle.left());
    move_to(&mut book, to);
    frame(&mut book, 120);
    assert!(book.cx.debug_bounds("card-q").unwrap().left() > middle.left());
    assert!(book.cx.debug_bounds("card-section-a").unwrap().left() < leading.left());
    assert_eq!(book.cx.debug_bounds("board-drop-line"), Some(line));
    book.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert!(!book.drawn("board-drop-line"));
    verify(&mut book, "pAaBbcdrqCefE", &before);
}

#[gpui::test]
fn outline_gap_follows_the_subtree_and_clears_on_leave_and_escape(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    book.cx.simulate_resize(size(px(1600.), px(1800.)));
    book.keys("ctrl-alt-v o alt-z home");
    reduced_motion(&mut book, false);
    let folder = book.cx.debug_bounds("outline-section-a").unwrap();
    let descendant = book.cx.debug_bounds("outline-d").unwrap();
    let following = book.cx.debug_bounds("outline-q").unwrap();
    let to = point(folder.center().x, folder.bottom() - px(5.));
    drag_from(&mut book, "outline-p");
    move_to(&mut book, to);
    frame(&mut book, 30);
    assert_eq!(book.cx.debug_bounds("outline-drop-line").unwrap().bottom(), descendant.bottom());
    assert!(book.cx.debug_bounds("outline-d").unwrap().bottom() < descendant.bottom());
    assert!(book.cx.debug_bounds("outline-q").unwrap().top() > following.top());

    move_to(&mut book, point(px(0.), px(0.)));
    assert!(!book.drawn("outline-drop-line"));
    assert_eq!(book.cx.debug_bounds("outline-d"), Some(descendant));
    move_to(&mut book, to);
    frame(&mut book, 120);
    reduced_motion(&mut book, true);
    assert!(book.drawn("outline-drop-line"));
    assert_eq!(book.cx.debug_bounds("outline-d"), Some(descendant));
    assert_eq!(book.cx.debug_bounds("outline-q"), Some(following));
    book.keys("escape");
    assert!(!book.drawn("outline-drop-line"));
    assert_eq!(persisted(&mut book).structure, before.structure);
}

#[gpui::test]
fn clipped_columns_do_not_offer_an_insertion_outside_the_board(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    book.keys("m");
    let board = book.cx.debug_bounds("corkboard-columns").unwrap();
    let folder = book.cx.debug_bounds("card-section-a").unwrap();
    book.cx.simulate_event(ScrollEvent {
        position: board.center(),
        delta: ScrollDelta::Pixels(point(board.left() - folder.left() - px(40.), px(0.))),
        ..Default::default()
    });
    book.cx.run_until_parked();
    let folder = book.cx.debug_bounds("card-section-a").unwrap();
    assert!(folder.left() < board.left());
    let visible = point(board.left() + px(12.), folder.center().y);
    let clipped = point(board.left() - px(12.), folder.center().y);
    assert!(folder.contains(&visible) && folder.contains(&clipped));
    drag_from(&mut book, "card-q");
    move_to(&mut book, visible);
    assert!(book.drawn("board-drop-line"));
    move_to(&mut book, clipped);
    assert!(!book.drawn("board-drop-line"));
    book.keys("escape");
}
