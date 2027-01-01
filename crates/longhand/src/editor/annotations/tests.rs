//! Annotations in the editor: decorations and marks, following edits (IME
//! included), the commands, the card, and link overrides. Annotations are
//! installed directly; the workspace's tests cover adding them by prompt.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{Entity, EntityInputHandler as _, Modifiers, TestAppContext, VisualTestContext};
use longhand_core::Slug;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, DocumentAnnotations, Status};
use longhand_core::mentions::{Ambiguous, AmbiguousMention, Linker, Mention};

use super::super::links::{Finder, HIDE_DELAY, HOVER_DELAY, Target};
use super::super::marks::{Mark, MarkKind};
use super::super::{Links, ProseEditor, ProseEditorEvent, ProseKind};
use super::{
    AcceptSuggestion, DeleteAnnotation, DontLinkHere, NextAnnotation, PreviousAnnotation, RejectSuggestion,
    RemoveLinkOverride, ResolveComment,
};
use crate::codex::EntityCard;
use crate::config::{Config, KeymapConfig, Preset};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// Links "Mara" (to mara) wherever it occurs as a word.
struct Names;

impl Finder for Names {
    fn find(&self, text: &str) -> Vec<Mention> {
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        text.match_indices("Mara")
            .map(|(i, m)| i..i + m.len())
            .filter(|r| !word(text[..r.start].chars().next_back()) && !word(text[r.end..].chars().next()))
            .map(|range| Mention::auto(range, slug("mara")))
            .collect()
    }

    fn find_ambiguous(&self, _: &str) -> Vec<AmbiguousMention> {
        Vec::new()
    }

    fn ambiguous(&self) -> &[Ambiguous] {
        &[]
    }
}

fn links() -> (Links, Rc<dyn Finder>) {
    let card = |id: &str, name: &str| {
        let card = EntityCard {
            id: slug(id),
            name: name.into(),
            type_id: slug("character"),
            ancestor_types: Vec::new(),
            type_name: "Character".into(),
            aliases: Vec::new(),
            summary: String::new(),
            time_note: None,
            fields: Vec::new(),
        };
        (slug(id), card)
    };
    let cards = BTreeMap::from([card("mara", "Mara Voss"), card("tobin", "Tobin")]);
    let cards = crate::codex::Cards::new(cards, Default::default());
    (Links { linker: Rc::new(Linker::default()), cards, exclude: None }, Rc::new(Names))
}

fn editor<'a>(
    cx: &'a mut TestAppContext,
    text: &str,
    annotations: DocumentAnnotations,
) -> (Entity<ProseEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset: Preset::Standard, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| ProseEditor::new(text, ProseKind::PlainText, window, cx));
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.install_links(Some(links()), cx);
        editor.set_annotations(annotations, cx);
    });
    cx.run_until_parked();
    (editor, cx)
}

fn comment(body: &str) -> Annotation {
    let mut a = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    a.body = body.into();
    a
}

fn suggestion(replacement: &str) -> Annotation {
    let mut a = Annotation::new(Kind::Suggestion, "harper");
    a.replacement = Some(replacement.into());
    a
}

/// Annotations on `text`, with their ids.
fn annotated(text: &str, items: Vec<(Annotation, Range<usize>)>) -> (DocumentAnnotations, Vec<String>) {
    let mut all = DocumentAnnotations::default();
    let ids = items.into_iter().map(|(a, range)| all.add(a, Some(range), text)).collect();
    (all, ids)
}

fn range_of(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, id: &str) -> Option<Range<usize>> {
    editor.read_with(cx, |e, _| e.annotations().range(id))
}

fn status_of(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, id: &str) -> Status {
    editor.read_with(cx, |e, _| e.annotations().get(id).unwrap().status)
}

fn text(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext) -> String {
    editor.read_with(cx, |e, cx| e.text(cx))
}

fn set_cursor(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, at: usize) {
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    cx.run_until_parked();
}

fn card_shown(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext) -> Option<Target> {
    editor.read_with(cx, |e, _| e.shown_card().cloned())
}

/// The styles on exactly `range`, as (background, underline).
fn styles_on(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, range: Range<usize>) -> Vec<(bool, bool)> {
    editor.read_with(cx, |editor, cx| {
        (editor.decorations(cx).iter())
            .filter(|d| d.range == range)
            .map(|d| (d.style.background_color.is_some(), d.style.underline.is_some()))
            .collect()
    })
}

fn changes(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext) -> Rc<RefCell<usize>> {
    let count = Rc::new(RefCell::new(0));
    let sink = count.clone();
    cx.update(|_, cx| {
        cx.subscribe(editor, move |_, event: &ProseEditorEvent, _| {
            if matches!(event, ProseEditorEvent::AnnotationsChanged) {
                *sink.borrow_mut() += 1;
            }
        })
        .detach()
    });
    count
}

fn quote_of(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, id: &str) -> String {
    editor.read_with(cx, |e, _| e.annotations().get(id).unwrap().anchor.as_ref().unwrap().quote.clone())
}

fn undo(cx: &mut VisualTestContext) {
    cx.dispatch_action(gpui_kit::component::input::Undo);
    cx.run_until_parked();
}

fn redo(cx: &mut VisualTestContext) {
    cx.dispatch_action(gpui_kit::component::input::Redo);
    cx.run_until_parked();
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

const TEXT: &str = "Mara left the harbour. The tide was out.";

#[gpui::test]
fn comments_and_suggestions_are_drawn_and_marked(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(comment("Why?"), 5..9), (suggestion("quay"), 14..21), (comment("Done"), 23..31)]);
    let (editor, cx) = editor(cx, TEXT, all);
    assert_eq!(styles_on(&editor, cx, 5..9), vec![(true, false)], "a comment: a faint background");
    assert_eq!(styles_on(&editor, cx, 14..21), vec![(false, true)], "a suggestion: an underline");
    let marks = editor.read_with(cx, |e, _| e.marks());
    let kinds: Vec<_> = marks.iter().map(|m| (m.range.clone(), m.kind)).collect();
    assert_eq!(kinds, vec![(5..9, MarkKind::Comment), (14..21, MarkKind::Suggestion), (23..31, MarkKind::Comment)]);

    // A resolved comment loses its background; its mark says it's closed.
    set_cursor(&editor, cx, 25);
    let changed = changes(&editor, cx);
    cx.dispatch_action(ResolveComment);
    assert_eq!(status_of(&editor, cx, &ids[2]), Status::Resolved);
    assert_eq!(*changed.borrow(), 1, "the workspace hears of it, to save");
    assert!(styles_on(&editor, cx, 23..31).is_empty());
    let marks = editor.read_with(cx, |e, _| e.marks());
    assert_eq!(marks.last(), Some(&Mark { range: 23..31, kind: MarkKind::Closed }));
}

#[gpui::test]
fn ranges_and_marks_follow_typing(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(comment("Why?"), 5..9)]);
    let (editor, cx) = editor(cx, TEXT, all);
    set_cursor(&editor, cx, 0);
    cx.simulate_input("Then ");
    assert_eq!(range_of(&editor, cx, &ids[0]), Some(10..14));
    assert_eq!(editor.read_with(cx, |e, _| e.marks()), vec![Mark { range: 10..14, kind: MarkKind::Comment }]);
    assert_eq!(styles_on(&editor, cx, 10..14), vec![(true, false)]);

    // Typing inside grows it.
    set_cursor(&editor, cx, 12);
    cx.simulate_input("xx");
    assert_eq!(range_of(&editor, cx, &ids[0]), Some(10..16));
}

#[gpui::test]
fn an_ime_commit_moves_ranges_like_typing(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(comment("Why?"), 5..9), (comment("Where?"), 14..21)]);
    let (editor, cx) = editor(cx, TEXT, all);
    set_cursor(&editor, cx, 10);
    // Composing, then committing: the input reports one whole-text edit.
    cx.update(|window, cx| {
        let state = editor.read(cx).state.clone();
        state.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
            state.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx);
            state.replace_text_in_range(None, "你", window, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "Mara left 你the harbour. The tide was out.");
    assert_eq!(range_of(&editor, cx, &ids[0]), Some(5..9), "before the composition: in place");
    assert_eq!(range_of(&editor, cx, &ids[1]), Some(17..24), "after it: moved by the character's bytes");
}

#[gpui::test]
fn applying_a_suggestion_is_one_undo_step(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(suggestion("quay"), 14..21), (comment("Tide?"), 27..31)]);
    let (editor, cx) = editor(cx, TEXT, all);
    set_cursor(&editor, cx, 16);
    cx.dispatch_action(AcceptSuggestion);
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "Mara left the quay. The tide was out.");
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Applied);
    assert_eq!(range_of(&editor, cx, &ids[0]), Some(14..18), "on its replacement");
    assert_eq!(range_of(&editor, cx, &ids[1]), Some(24..28), "the comment after it moved");
    assert!(styles_on(&editor, cx, 14..18).is_empty(), "no longer underlined");

    let changed = changes(&editor, cx);
    undo(cx);
    assert_eq!(text(&editor, cx), TEXT, "one undo restores the text");
    assert_eq!(range_of(&editor, cx, &ids[1]), Some(27..31));
    // … and the suggestion: open again, on its original text, which it
    // can be applied to again.
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Open);
    assert_eq!(range_of(&editor, cx, &ids[0]), Some(14..21));
    assert_eq!(styles_on(&editor, cx, 14..21), vec![(false, true)], "underlined again");
    assert_eq!(quote_of(&editor, cx, &ids[0]), "harbour");
    assert!(*changed.borrow() > 0, "the workspace hears of it, to save");

    redo(cx);
    assert_eq!(text(&editor, cx), "Mara left the quay. The tide was out.");
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Applied);
    assert_eq!(range_of(&editor, cx, &ids[0]), Some(14..18));
    assert_eq!(quote_of(&editor, cx, &ids[0]), "quay");

    // Undone again, then applied again by hand: a new step.
    undo(cx);
    set_cursor(&editor, cx, 16);
    cx.dispatch_action(AcceptSuggestion);
    cx.run_until_parked();
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Applied);
    undo(cx);
    assert_eq!((text(&editor, cx).as_str(), status_of(&editor, cx, &ids[0])), (TEXT, Status::Open));
}

#[gpui::test]
fn undo_puts_a_suggestion_back_on_its_text_whatever_the_replacement(cx: &mut TestAppContext) {
    // A deletion leaves an empty range, and an extension ("harbours") an
    // edit at the range's end: neither moves the range as wanted by itself.
    for replacement in ["", "harbours", "the harbour"] {
        let mut app = cx.clone();
        let (all, ids) = annotated(TEXT, vec![(suggestion(replacement), 14..21)]);
        let (editor, cx) = editor(&mut app, TEXT, all);
        set_cursor(&editor, cx, 16);
        cx.dispatch_action(AcceptSuggestion);
        cx.run_until_parked();
        let applied = TEXT.replacen("harbour", replacement, 1);
        assert_eq!(text(&editor, cx), applied);
        undo(cx);
        assert_eq!(text(&editor, cx), TEXT);
        assert_eq!(range_of(&editor, cx, &ids[0]), Some(14..21), "{replacement:?}");
        assert_eq!(status_of(&editor, cx, &ids[0]), Status::Open);
        redo(cx);
        assert_eq!(text(&editor, cx), applied);
        assert_eq!(range_of(&editor, cx, &ids[0]), Some(14..14 + replacement.len()), "{replacement:?}");
        assert_eq!(status_of(&editor, cx, &ids[0]), Status::Applied);
    }
}

#[gpui::test]
fn rejecting_and_resolving_are_undo_steps(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(suggestion("quay"), 14..21), (comment("Tide?"), 27..31)]);
    let (editor, cx) = editor(cx, TEXT, all);
    set_cursor(&editor, cx, 15);
    cx.dispatch_action(RejectSuggestion);
    set_cursor(&editor, cx, 0);
    cx.simulate_input("So ");
    set_cursor(&editor, cx, 31);
    cx.dispatch_action(ResolveComment);
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Rejected);
    assert_eq!(status_of(&editor, cx, &ids[1]), Status::Resolved);

    // In order: the resolve, the typing, the reject.
    undo(cx);
    assert_eq!(status_of(&editor, cx, &ids[1]), Status::Open);
    assert_eq!(text(&editor, cx), format!("So {TEXT}"), "a status step changes no text");
    undo(cx);
    assert_eq!(text(&editor, cx), TEXT);
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Rejected);
    undo(cx);
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Open);
    assert_eq!(styles_on(&editor, cx, 14..21), vec![(false, true)], "underlined again");

    redo(cx);
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Rejected);
    redo(cx);
    redo(cx);
    assert_eq!(status_of(&editor, cx, &ids[1]), Status::Resolved);
    assert_eq!(range_of(&editor, cx, &ids[1]), Some(30..34));
}

#[gpui::test]
fn rejecting_and_deleting(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(suggestion("quay"), 14..21), (comment("Tide?"), 27..31)]);
    let (editor, cx) = editor(cx, TEXT, all);
    set_cursor(&editor, cx, 15);
    cx.dispatch_action(RejectSuggestion);
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Rejected);
    assert_eq!(text(&editor, cx), TEXT);

    // Delete acts on what's under the cursor; a closed suggestion is left.
    cx.dispatch_action(DeleteAnnotation);
    assert!(editor.read_with(cx, |e, _| e.annotations().get(&ids[0]).is_some()));
    set_cursor(&editor, cx, 28);
    cx.dispatch_action(DeleteAnnotation);
    assert!(editor.read_with(cx, |e, _| e.annotations().get(&ids[1]).is_none()));
}

#[gpui::test]
fn next_and_previous_move_and_show_cards(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(comment("One"), 5..9), (suggestion("quay"), 14..21), (comment("Two"), 27..31)]);
    let (editor, cx) = editor(cx, TEXT, all);
    set_cursor(&editor, cx, 0);
    cx.dispatch_action(NextAnnotation);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 5);
    assert_eq!(card_shown(&editor, cx), Some(Target::Annotation { range: 5..9, id: ids[0].clone() }));
    cx.dispatch_action(NextAnnotation);
    cx.dispatch_action(NextAnnotation);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 27);
    cx.dispatch_action(NextAnnotation);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 5, "wraps around");
    cx.dispatch_action(PreviousAnnotation);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 27);
    draw(cx);
    assert!(cx.debug_bounds("annotation-card").is_some(), "the card is drawn");

    // With the card shown, a command acts on it.
    cx.dispatch_action(ResolveComment);
    assert_eq!(status_of(&editor, cx, &ids[2]), Status::Resolved);
}

#[gpui::test]
fn hovering_a_suggestion_shows_apply_and_reject(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(suggestion("quay"), 14..21)]);
    let (editor, cx) = editor(cx, TEXT, all);
    draw(cx);
    let harbour = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(14..21))).unwrap();
    cx.simulate_mouse_move(harbour.center(), None, Modifiers::none());
    cx.executor().advance_clock(HOVER_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(card_shown(&editor, cx), Some(Target::Annotation { range: 14..21, id: ids[0].clone() }));
    draw(cx);
    let card = cx.debug_bounds("annotation-card").expect("the card is drawn");
    assert!(card.top() >= harbour.bottom(), "below the text");
    let apply = cx.debug_bounds("annotation-apply").expect("Apply");
    assert!(cx.debug_bounds("annotation-reject").is_some(), "Reject");
    cx.simulate_mouse_move(apply.center(), None, Modifiers::none());
    cx.executor().advance_clock(HIDE_DELAY * 2);
    cx.run_until_parked();
    cx.simulate_click(apply.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "Mara left the quay. The tide was out.");
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Applied);
}

#[gpui::test]
fn link_overrides_change_links(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Mara met the boatman. Mara waved.", DocumentAnnotations::default());
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(1)), Some(slug("mara")));

    // "Don't link here" on the name under the cursor.
    set_cursor(&editor, cx, 2);
    cx.dispatch_action(DontLinkHere);
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(1)), None);
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(23)), Some(slug("mara")), "only here");
    let overrides = editor.read_with(cx, |e, _| e.link_overrides());
    assert_eq!(overrides.len(), 1);
    assert_eq!((overrides[0].range.clone(), overrides[0].target.clone()), (0..4, None));
    // It follows edits, and so does what it suppresses.
    set_cursor(&editor, cx, 0);
    cx.simulate_input("So ");
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(4)), None);

    // Removing it links the name again.
    set_cursor(&editor, cx, 4);
    cx.dispatch_action(RemoveLinkOverride);
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(4)), Some(slug("mara")));

    // A link by hand: "boatman" is Tobin.
    let boatman = text(&editor, cx).find("boatman").unwrap();
    let mut link = Annotation::new(Kind::Link, AUTHOR_HUMAN);
    link.target = Some(slug("tobin"));
    editor.update(cx, |e, cx| e.add_annotation(link, Some(boatman..boatman + 7), cx));
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(boatman + 2)), Some(slug("tobin")));
}

#[gpui::test]
fn an_editor_without_annotations_takes_none(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| ProseEditor::new("Mara left.", ProseKind::PlainText, window, cx));
    let added = editor.update(cx, |e, cx| e.add_annotation(comment("No"), Some(0..4), cx));
    assert_eq!(added, None, "an entity sheet's prose takes no annotations");
    assert!(editor.read_with(cx, |e, _| e.annotations().is_empty()));
}

#[gpui::test]
fn a_hand_made_link_shows_remove_on_its_card(cx: &mut TestAppContext) {
    let text = "Mara met the boatman.";
    let mut link = Annotation::new(Kind::Link, AUTHOR_HUMAN);
    link.target = Some(slug("tobin"));
    let (all, _) = annotated(text, vec![(link, 13..20)]);
    let (editor, cx) = editor(cx, text, all);
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(15)), Some(slug("tobin")));
    draw(cx);
    let boatman = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(13..20))).unwrap();
    cx.simulate_mouse_move(boatman.center(), None, Modifiers::none());
    cx.executor().advance_clock(HOVER_DELAY * 2);
    cx.run_until_parked();
    assert!(matches!(card_shown(&editor, cx), Some(Target::Entity { range, id, .. }) if range == (13..20) && id == slug("tobin")));
    draw(cx);
    let remove = cx.debug_bounds("annotation-remove-link").expect("Remove link, on the entity's card");
    cx.simulate_mouse_move(remove.center(), None, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_click(remove.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(15)), None);
    assert!(editor.read_with(cx, |e, _| e.annotations().is_empty()));
}

#[gpui::test]
fn the_context_menu_offers_what_applies_at_the_cursor(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Mara met the boatman.", DocumentAnnotations::default());
    let labels = |editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, index: usize| {
        let groups = editor.read_with(cx, |e, cx| e.context_menu_groups(cx));
        groups.get(index).map(|g| g.iter().map(|(label, _)| label.to_string()).collect::<Vec<_>>()).unwrap_or_default()
    };
    set_cursor(&editor, cx, 2);
    let on_text = ["Add comment…", "Add TODO text…", "Add provisional text…"];
    assert_eq!(labels(&editor, cx, 1), on_text);
    assert_eq!(labels(&editor, cx, 2), ["Link to entry…", "Don't link here", "Go to entry", "Open entry to the side"]);
    set_cursor(&editor, cx, 15);
    let on_word = ["Add “boatman” to Codex…", "Another name for…", "Link to entry…"];
    assert_eq!(labels(&editor, cx, 2), on_word, "a word, not a name");
}

#[gpui::test]
fn clean_page_keeps_hidden_annotations_attached(cx: &mut TestAppContext) {
    use crate::editor::MarkSettings;
    let (all, ids) = annotated(TEXT, vec![(comment("Why?"), 5..9), (suggestion("quay"), 14..21)]);
    let (editor, cx) = editor(cx, TEXT, all);
    let settings = MarkSettings { hide_comments: true, ..Default::default() };
    editor.update(cx, |e, cx| e.set_mark_settings(MarkSettings { clean_page: true, ..settings }, cx));
    set_cursor(&editor, cx, 0);
    cx.simulate_input("Then ");
    draw(cx);
    assert!(cx.debug_bounds("mark-ruler").is_none());
    editor.read_with(cx, |e, cx| {
        assert!(e.marks().is_empty() && e.painted_marks().is_empty());
        assert!(e.target_at(20).is_none() && e.decorations(cx).is_empty());
    });
    assert_eq!(range_of(&editor, cx, &ids[0]), Some(10..14));
    editor.update(cx, |e, cx| e.set_mark_settings(settings, cx));
    assert_eq!(editor.read_with(cx, |e, _| e.marks()), vec![Mark { range: 19..26, kind: MarkKind::Suggestion }]);
    assert_eq!(styles_on(&editor, cx, 19..26), vec![(false, true)]);
}
