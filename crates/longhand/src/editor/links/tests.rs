//! Entity links, with a stand-in for the linker: names are found by plain
//! word-bounded search.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{Bounds, Entity, Modifiers, Pixels, Point, TestAppContext, VisualTestContext, point};
use longhand_core::Slug;
use longhand_core::mentions::{Ambiguous, AmbiguousMention, Linker, Mention};

use super::super::{GoToEntity, Links, ProseEditor, ProseEditorEvent, ProseKind};
use super::{Finder, HIDE_DELAY, HOVER_DELAY, Target};
use crate::codex::EntityCard;
use crate::config::{Config, KeymapConfig, Preset};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// Finds names by plain search, at word boundaries.
struct Names {
    linked: Vec<(&'static str, Slug)>,
    ambiguous: Vec<Ambiguous>,
}

fn occurrences<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    text.match_indices(name).map(|(i, m)| i..i + m.len()).filter(move |r| {
        !word(text[..r.start].chars().next_back()) && !word(text[r.end..].chars().next())
    })
}

impl Finder for Names {
    fn find(&self, text: &str) -> Vec<Mention> {
        let mut found: Vec<_> = (self.linked.iter())
            .flat_map(|(name, id)| occurrences(text, name).map(|range| Mention::auto(range, id.clone())))
            .collect();
        found.sort_by_key(|m| m.range.start);
        found
    }

    fn find_ambiguous(&self, text: &str) -> Vec<AmbiguousMention> {
        let mut found: Vec<_> = (self.ambiguous.iter().enumerate())
            .flat_map(|(ix, a)| occurrences(text, &a.name).map(move |range| AmbiguousMention { range, name: ix }))
            .collect();
        found.sort_by_key(|m| m.range.start);
        found
    }

    fn ambiguous(&self) -> &[Ambiguous] {
        &self.ambiguous
    }
}

fn card(id: &str, name: &str, type_name: &str, aliases: &[&str], summary: &str) -> (Slug, EntityCard) {
    let card = EntityCard {
        id: slug(id),
        name: name.into(),
        type_id: slug(&type_name.to_lowercase()),
        ancestor_types: Vec::new(),
        type_name: type_name.into(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        summary: summary.into(),
        time_note: None,
        fields: Vec::new(),
    };
    (slug(id), card)
}

/// Mara (also "Mara Voss"), the Kestrel, and "Captain", which both Mara
/// and Oren use.
fn links(exclude: Option<&str>) -> (Links, Rc<dyn Finder>) {
    let cards = BTreeMap::from([
        card("mara", "Mara Voss", "Character", &["Mara"], "A smuggler with a conscience."),
        card("oren", "Oren", "Character", &[], ""),
        card("kestrel", "Kestrel", "Ship", &[], "A fast cutter."),
    ]);
    let names = Names {
        linked: vec![("Mara", slug("mara")), ("Kestrel", slug("kestrel"))],
        ambiguous: vec![Ambiguous { name: "Captain".into(), entities: vec![slug("mara"), slug("oren")] }],
    };
    let links =
        Links { linker: Rc::new(Linker::default()), cards: crate::codex::Cards::new(cards, Default::default()), exclude: exclude.map(slug) };
    (links, Rc::new(names))
}

fn editor<'a>(cx: &'a mut TestAppContext, text: &str) -> (Entity<ProseEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset: Preset::Standard, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| ProseEditor::new(text, ProseKind::PlainText, window, cx));
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.install_links(Some(links(None)), cx);
    });
    cx.run_until_parked();
    (editor, cx)
}

/// The decorations on `range`, as (has underline, has background, italic).
fn styles_on(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, range: Range<usize>) -> Vec<(bool, bool, bool)> {
    editor.read_with(cx, |editor, cx| {
        (editor.decorations(cx).iter())
            .filter(|d| d.range == range)
            .map(|d| {
                let s = d.style;
                (s.underline.is_some(), s.background_color.is_some(), s.font_style == Some(gpui::FontStyle::Italic))
            })
            .collect()
    })
}

fn opened(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<Slug>>> {
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sink = opened.clone();
    cx.update(|_, cx| {
        cx.subscribe(editor, move |_, event: &ProseEditorEvent, _| {
            if let ProseEditorEvent::OpenEntity { id, .. } = event {
                sink.borrow_mut().push(id.clone());
            }
        })
        .detach()
    });
    opened
}

fn set_cursor(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, at: usize) {
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    cx.run_until_parked();
}

fn card_shown(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext) -> Option<Target> {
    editor.read_with(cx, |e, _| e.hover.card.clone())
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn bounds_of(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext, range: Range<usize>) -> Bounds<Pixels> {
    draw(cx);
    editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&range)).expect("laid out")
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
}

#[gpui::test]
fn names_are_underlined_alongside_markdown_styles(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "*Mara* boarded the Kestrel. Captain?");
    // "Mara" is italic (emphasis covers it) and underlined, by two
    // decorations that the input merges property by property.
    let mara = 1..5;
    assert!(styles_on(&editor, cx, mara.clone()).contains(&(true, false, false)), "linked: an underline");
    let italic = editor.read_with(cx, |e, cx| {
        (e.decorations(cx).iter())
            .any(|d| d.range.start <= mara.start && mara.end <= d.range.end && d.style.font_style.is_some())
    });
    assert!(italic, "the emphasis is still there");
    assert_eq!(styles_on(&editor, cx, 19..26), vec![(true, false, false)], "Kestrel");
    assert_eq!(styles_on(&editor, cx, 28..35), vec![(true, true, false)], "ambiguous: underline and tint");
}

#[gpui::test]
fn mention_at_counts_both_edges(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Then Mara left.");
    let at = |cx: &mut VisualTestContext, offset| editor.read_with(cx, |e, _| e.mention_at(offset));
    assert_eq!(at(cx, 4), None);
    assert_eq!(at(cx, 5), Some(slug("mara")));
    assert_eq!(at(cx, 7), Some(slug("mara")));
    assert_eq!(at(cx, 9), Some(slug("mara")));
    assert_eq!(at(cx, 10), None);
}

#[gpui::test]
fn links_follow_edits(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, " left.");
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(0)), None);
    set_cursor(&editor, cx, 0);
    cx.simulate_input("Mara");
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(2)), Some(slug("mara")));
    assert_eq!(styles_on(&editor, cx, 0..4), vec![(true, false, false)]);
}

#[gpui::test]
fn the_excluded_entity_is_not_linked(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Mara on the Kestrel.");
    editor.update(cx, |e, cx| e.install_links(Some(links(Some("mara"))), cx));
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(1)), None);
    assert!(styles_on(&editor, cx, 0..4).is_empty());
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(12)), Some(slug("kestrel")));
}

#[gpui::test]
fn links_off(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "*Mara* left.");
    editor.update(cx, |e, cx| e.set_links(None, cx));
    assert_eq!(editor.read_with(cx, |e, _| e.mention_at(2)), None);
    assert!(styles_on(&editor, cx, 1..5).is_empty());
    let italic = editor.read_with(cx, |e, cx| e.decorations(cx).iter().any(|d| d.style.font_style.is_some()));
    assert!(italic, "Markdown styles stay");
}

#[gpui::test]
fn go_to_entity_opens_the_name_at_the_cursor(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Then Mara left. Captain?");
    let opened = opened(&editor, cx);

    set_cursor(&editor, cx, 9); // At the end of "Mara".
    cx.dispatch_action(GoToEntity);
    assert_eq!(*opened.borrow(), vec![slug("mara")]);

    set_cursor(&editor, cx, 12); // In "left".
    cx.dispatch_action(GoToEntity);
    assert_eq!(opened.borrow().len(), 1, "nothing to open");
    assert_eq!(card_shown(&editor, cx), None);

    set_cursor(&editor, cx, 18); // In "Captain".
    cx.dispatch_action(GoToEntity);
    assert_eq!(opened.borrow().len(), 1, "an ambiguous name opens nothing…");
    assert_eq!(card_shown(&editor, cx), Some(Target::Ambiguous { range: 16..23, name: 0 }), "…but shows the candidates");
    draw(cx);
    let oren = cx.debug_bounds("entity-candidate-1").expect("the second candidate");
    cx.simulate_click(oren.center(), Modifiers::none());
    assert_eq!(*opened.borrow(), vec![slug("mara"), slug("oren")]);
    assert_eq!(card_shown(&editor, cx), None);
}

#[gpui::test]
fn hovering_a_name_shows_its_card(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Then Mara left the harbour.");
    let opened = opened(&editor, cx);
    let mara = bounds_of(&editor, cx, 5..9);
    let left = bounds_of(&editor, cx, 10..14);

    hover(cx, mara.center());
    cx.executor().advance_clock(HOVER_DELAY / 2);
    cx.run_until_parked();
    assert_eq!(card_shown(&editor, cx), None, "not yet");
    cx.executor().advance_clock(HOVER_DELAY);
    cx.run_until_parked();
    assert!(matches!(card_shown(&editor, cx), Some(Target::Entity { range, id, .. }) if range == (5..9) && id == slug("mara")));
    draw(cx);
    let card = cx.debug_bounds("entity-card").expect("the card is drawn");
    assert!(card.top() >= mara.bottom(), "below the name");

    // Moving away hides it.
    hover(cx, left.center());
    cx.executor().advance_clock(HIDE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(card_shown(&editor, cx), None);

    hover(cx, mara.center());
    cx.executor().advance_clock(HOVER_DELAY * 2);
    cx.run_until_parked();
    draw(cx);
    let card = cx.debug_bounds("entity-card").expect("shown again");
    // The mouse can travel onto the card, and clicking it opens the entity.
    hover(cx, card.center());
    cx.executor().advance_clock(HIDE_DELAY * 2);
    cx.run_until_parked();
    assert!(card_shown(&editor, cx).is_some(), "the card stays while the mouse is on it");
    cx.simulate_click(card.center(), Modifiers::none());
    assert_eq!(*opened.borrow(), vec![slug("mara")]);
    assert_eq!(card_shown(&editor, cx), None);
}

#[gpui::test]
fn the_pointer_past_a_line_end_is_not_on_a_name(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Then Mara\nAnd more text here.");
    let mara = bounds_of(&editor, cx, 5..9);
    hover(cx, point(mara.right() + gpui::px(40.), mara.center().y));
    cx.executor().advance_clock(HOVER_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(card_shown(&editor, cx), None);
}

#[gpui::test]
fn hiding_links_preserves_mentions_and_emphasis(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "*Mara* left.");
    editor.update(cx, |editor, cx| {
        editor.set_mark_settings(crate::editor::MarkSettings { hide_links: true, ..Default::default() }, cx);
    });
    editor.read_with(cx, |e, cx| {
        assert!(e.target_at(3).is_none());
        assert_eq!(e.mention_at(3), Some(slug("mara")));
        let spans = e.decorations(cx);
        assert!(spans.iter().any(|d| d.style.font_style.is_some()));
        assert!(spans.iter().all(|d| d.style.underline.is_none()));
    });
}

#[gpui::test]
fn adjacent_links_to_the_same_entry_consolidate_for_hover_and_underline(cx: &mut TestAppContext) {
    let text = "Michael Reinford arrived.";
    let id = slug("michael-reinford");
    let first = vec!["Michael".to_owned()];
    let last = vec!["Reinford".to_owned()];
    let linker = Rc::new(Linker::from_entities([longhand_core::mentions::LinkEntity {
        id: &id,
        name: "Michael Reinford",
        first_names: &first,
        last_names: &last,
        aliases: &[],
        extra_names: &[],
    }]));
    let cards = crate::codex::Cards::new(
        BTreeMap::from([card("michael-reinford", "Michael Reinford", "Character", &[], "A detective.")]),
        Default::default(),
    );
    let (editor, cx) = {
        cx.update(|cx| {
            gpui_kit::init(cx);
            let config = Config { keymap: KeymapConfig { preset: Preset::Standard, ..Default::default() }, ..Default::default() };
            crate::app::init_with(config, None, cx);
        });
        cx.add_window_view(|window, cx| {
            let mut ed = ProseEditor::new_with(text, ProseKind::Formatted, window, cx, |_, _, _| {});
            ed.set_links(Some(Links { linker: linker.clone(), cards, exclude: None }), cx);
            ed
        })
    };
    draw(cx);
    // Single consolidated underline spanning "Michael Reinford" (0..16).
    editor.read_with(cx, |e, cx| {
        let underlined: Vec<Range<usize>> =
            e.decorations(cx).into_iter().filter(|d| d.style.underline.is_some()).map(|d| d.range).collect();
        assert_eq!(underlined, vec![0..16]);
        // Hovering either word or the space between them resolves to the same Target.
        assert_eq!(e.target_at(2), e.target_at(7));
        assert_eq!(e.target_at(2), e.target_at(11));
        assert!(matches!(e.target_at(2), Some(Target::Entity { range, ref mentions, .. }) if range == (0..16) && mentions.len() == 2));
    });
}

#[gpui::test]
fn web_menu_selects_the_definition_only_on_pages(cx: &mut TestAppContext) {
    use super::super::web::WebAction;
    let text = "[Map][source]\n\n[source]: https://Example.org";
    let (editor, cx) = editor(cx, text);
    set_cursor(&editor, cx, 2);
    editor.update_in(cx, |e, window, cx| {
        assert!(e.web_at(2).is_none());
        e.enable_web_links(cx);
        assert!(e.context_menu_groups(cx).iter().flatten().any(|(label, _)| label == "Copy link address"));
        e.on_web_action(&WebAction::Copy, window, cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("https://Example.org"));
        e.on_web_action(&WebAction::Edit, window, cx);
        assert_eq!(&text[e.state.read(cx).selected_range()], "https://Example.org");
    });
}

#[gpui::test]
fn web_pointer_targets_the_label(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "See [Map](https://example.org)");
    editor.update(cx, |e, cx| e.enable_web_links(cx));
    let label = bounds_of(&editor, cx, 5..8).center();
    let prose = bounds_of(&editor, cx, 0..3).center();
    editor.read_with(cx, |e, cx| {
        assert_eq!(e.web_hit(label, cx), Some("https://example.org"));
        assert_eq!(e.web_hit(prose, cx), None);
    });
}
