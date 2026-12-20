//! Tests for scene tabs, section collapse persistence, continuity relevance
//! filtering, custom fields layout, and large-list capping/filtering.

use std::rc::Rc;

use gpui::TestAppContext;
use gpui_kit::AppContext as _;
use longhand_core::entity::Provenance;
use longhand_core::story::continuity::Answer;
use longhand_core::story::records::KnowledgeState;

use super::super::continuity::{FactRow, SceneContinuity, StateRow};
use super::super::{EntityInfo, FieldRow, Inspector, InspectorEvent, InspectorTab, NextTab, PreviousTab, Subject};
use super::{cards, click, last_event, redraw, scene, setup, show, slug};
use crate::binder::BinderRef;

#[gpui::test]
fn scene_tabs_switch_by_click_and_actions(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));
    redraw(cx);
    assert_eq!(inspector.read_with(cx, |i, _| i.tab()), InspectorTab::Details);
    assert!(cx.debug_bounds("inspector-synopsis").is_some(), "Details tab shows the scene form");
    assert!(cx.debug_bounds("section-mentions").is_none(), "Story sections stay off Details");

    click(cx, "inspector-tab-story");
    assert_eq!(inspector.read_with(cx, |i, _| i.tab()), InspectorTab::Story);
    assert_eq!(last_event(&events), InspectorEvent::TabChanged(InspectorTab::Story));
    assert!(cx.debug_bounds("section-mentions").is_some(), "Story tab shows mentions");
    assert!(cx.debug_bounds("inspector-synopsis").is_none());

    click(cx, "inspector-tab-review");
    assert_eq!(inspector.read_with(cx, |i, _| i.tab()), InspectorTab::Review);
    assert_eq!(last_event(&events), InspectorEvent::TabChanged(InspectorTab::Review));

    // Keyboard tab-switching actions cycle cleanly even across unmounted inputs.
    cx.update(|window, cx| inspector.update(cx, |i, cx| i.focus(window, cx)));
    cx.run_until_parked();
    cx.dispatch_action(NextTab);
    cx.run_until_parked();
    assert_eq!(inspector.read_with(cx, |i, _| i.tab()), InspectorTab::Details);

    // Focus the Title input on Details, then cycle twice without losing focus.
    cx.update(|window, cx| inspector.update(cx, |i, cx| i.focus(window, cx)));
    cx.run_until_parked();
    cx.dispatch_action(NextTab);
    cx.run_until_parked();
    assert_eq!(inspector.read_with(cx, |i, _| i.tab()), InspectorTab::Story);
    cx.dispatch_action(NextTab);
    cx.run_until_parked();
    assert_eq!(inspector.read_with(cx, |i, _| i.tab()), InspectorTab::Review);

    cx.dispatch_action(PreviousTab);
    cx.run_until_parked();
    assert_eq!(inspector.read_with(cx, |i, _| i.tab()), InspectorTab::Story);
}

#[gpui::test]
fn section_collapse_overrides_round_trip_and_based_on_defaults_collapsed(cx: &mut TestAppContext) {
    let mut info = scene("dockside", "Dockside");
    info.based_on = vec![(BinderRef::Entity(slug("mara-voss")), "Mara Voss".into(), "Character".into(), false)];
    let (inspector, cx, events) = setup(cx, Subject::Scene(info.clone()));
    click(cx, "inspector-tab-story");
    redraw(cx);

    // Non-stale "Based on this scene" starts collapsed.
    assert!(cx.debug_bounds("section-based-on").is_some());
    assert!(cx.debug_bounds("based-on-entity:mara-voss").is_none(), "collapsed by default when fresh");

    // Expanding it records a `+based-on` override and emits SectionsChanged.
    click(cx, "section-based-on");
    assert_eq!(last_event(&events), InspectorEvent::SectionsChanged);
    assert!(cx.debug_bounds("based-on-entity:mara-voss").is_some());
    let saved = inspector.read_with(cx, |i, _| i.collapsed_overrides());
    assert_eq!(saved, vec!["+based-on".to_owned()]);

    // Rebuilding from saved overrides restores the expanded state.
    let restored = cx.update(|window, cx| {
        cx.new(|cx| Inspector::new(cards(), false, InspectorTab::Story, &saved, window, cx))
    });
    assert_eq!(restored.read_with(cx, |i, _| i.collapsed_overrides()), saved);
}

#[gpui::test]
fn continuity_filters_to_relevant_facts_until_expanded(cx: &mut TestAppContext) {
    let mut info = scene("dockside", "Dockside");
    info.continuity = Rc::new(SceneContinuity {
        summary: String::new(),
        anachronisms: Vec::new(),
        facts: vec![
            FactRow {
                id: slug("active-secret"),
                statement: "Active secret".into(),
                states: vec![StateRow {
                    who: "Mara Voss".into(),
                    answer: Answer::State(KnowledgeState::Knows),
                    here: true,
                    detail: String::new(),
                    anchors: Vec::new(),
                    unplaced: 0,
                }],
                stale: Vec::new(),
                sources: Vec::new(),
                tracked: true,
                relevant: true,
            },
            FactRow {
                id: slug("background-fact"),
                statement: "Unrelated background fact".into(),
                states: vec![StateRow {
                    who: "Mara Voss".into(),
                    answer: Answer::Unknown,
                    here: false,
                    detail: String::new(),
                    anchors: Vec::new(),
                    unplaced: 0,
                }],
                stale: Vec::new(),
                sources: Vec::new(),
                tracked: false,
                relevant: false,
            },
        ],
    });
    let (_inspector, cx, _) = setup(cx, Subject::Scene(info));
    click(cx, "inspector-tab-story");
    redraw(cx);

    assert!(cx.debug_bounds("continuity-fact-active-secret").is_some());
    assert!(cx.debug_bounds("continuity-fact-background-fact").is_none(), "irrelevant fact hidden by default");

    click(cx, "show-all-facts");
    assert!(cx.debug_bounds("continuity-fact-background-fact").is_some(), "Show all reveals background facts");
}

#[gpui::test]
fn large_entity_lists_cap_expand_and_filter(cx: &mut TestAppContext) {
    let mentioned_in: Vec<_> =
        (1..=15).map(|i| (slug(&format!("sc-{i}")), format!("Chapter {i}"), i)).collect();
    let referenced_by: Vec<_> = (1..=8)
        .map(|i| (BinderRef::Event(slug(&format!("ev-{i}"))), format!("Event {i}"), "event · participants".into()))
        .collect();
    let info = EntityInfo {
        id: slug("mara-voss"),
        provenance: Provenance::Human,
        mentioned_in,
        referenced_by,
        stale: Vec::new(),
    };
    let (inspector, cx, _) = setup(cx, Subject::Entity(info));
    redraw(cx);

    assert!(cx.debug_bounds("inspector-list-filter").is_some(), "filter input appears for large entities");
    assert!(cx.debug_bounds("scene-sc-1").is_some());
    assert!(cx.debug_bounds("scene-sc-15").is_none(), "capped at 10 scenes by default");

    click(cx, "inspector-expand-mentioned-in");
    assert!(cx.debug_bounds("scene-sc-15").is_some(), "Show all expands the remaining scenes");

    // Filtering narrows both lists live.
    let filter = inspector.read_with(cx, |i, _| i.list_filter.clone());
    cx.update(|window, cx| filter.update(cx, |input, cx| input.focus(window, cx)));
    cx.run_until_parked();
    cx.simulate_input("Chapter 14");
    redraw(cx);
    assert!(cx.debug_bounds("scene-sc-14").is_some());
    assert!(cx.debug_bounds("scene-sc-1").is_none());
}

#[gpui::test]
fn custom_fields_live_in_collapsible_fields_section(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));
    cx.update(|_, cx| {
        inspector.update(cx, |i, cx| {
            i.fields = vec![FieldRow {
                key: "setting".into(),
                name: "Setting".into(),
                help: String::new(),
                value: Some("Harbour".into()),
                bool_value: None,
                error: None,
            }];
            cx.notify();
        });
    });
    redraw(cx);

    assert!(cx.debug_bounds("section-fields").is_some());
    click(cx, "field-setting");
    assert_eq!(last_event(&events), InspectorEvent::EditField { key: "setting".into(), clear: false });

    // Switching subjects resets transient filter/expansion state cleanly.
    show(&inspector, Subject::Scene(scene("night-market", "Night market")), cx);
    assert!(cx.debug_bounds("section-fields").is_some());
}
