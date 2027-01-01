//! What every sheet does: opening without changing the record, the
//! header's staleness and Mark up to date, and the keys that move in and
//! out of fields.

use gpui::{Focusable as _, TestAppContext};
use longhand_core::entity::Provenance;
use longhand_core::story::time::DateText;
use longhand_core::story::{Event, RecordRef};

use super::super::{FocusForm, Form, LeaveField};
use super::{Fixture, open, slug};
use crate::binder::BinderRef;
use crate::story::AnyRecord;

#[gpui::test]
fn opening_changes_nothing_and_keeps_unknown_keys(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let loaded = f.project.record::<Event>(&slug("the-wedding")).unwrap().clone();
    assert_eq!(f.record(), AnyRecord::Event(loaded.clone()));
    assert_eq!(loaded.extra.get("weather").and_then(|v| v.as_str()), Some("rain"));

    // An edit elsewhere keeps the event's and the time's unknown keys.
    f.type_time("1181-09-02");
    let event = f.event();
    assert_eq!(event.extra.get("weather").and_then(|v| v.as_str()), Some("rain"));
    assert_eq!(event.time.as_ref().unwrap().extra.get("mood"), Some(&serde_json::json!("grim")));
    assert_eq!(event.time.unwrap().at, Some(DateText("1181-09-02".into())));
}

#[gpui::test]
fn the_header_shows_staleness_and_marks_up_to_date(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let stale = f.sheet.read_with(f.cx, |s, _| s.lookup.stale.clone());
    assert_eq!(stale.len(), 1);
    assert_eq!((stale[0].0.as_str(), stale[0].1.as_str()), ("untitled-scene", "Untitled scene"));
    f.sheet.update(f.cx, |s, cx| s.mark_up_to_date(cx));
    assert_eq!(*f.log.borrow(), ["up to date the-wedding"]);

    // Once the project has done it (and the agent's record is reviewed),
    // the sheet follows.
    f.project.mark_up_to_date(&RecordRef::Event(slug("the-wedding"))).unwrap();
    f.project.set_record_provenance::<Event>(&slug("the-wedding"), Provenance::Confirmed).unwrap();
    let project = &f.project;
    f.sheet.update(f.cx, |s, cx| s.project_changed(project, cx));
    assert!(f.sheet.read_with(f.cx, |s, _| s.lookup.stale.is_empty()));
    let event = f.event();
    assert_eq!(event.provenance, Provenance::Confirmed);
    assert_eq!(&event.source_hashes, &f.project.record::<Event>(&slug("the-wedding")).unwrap().source_hashes);
}

#[gpui::test]
fn keys_move_in_and_out_of_fields(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let in_time = |f: &mut Fixture| {
        f.sheet.update_in(f.cx, |s, window, cx| match &s.form {
            Form::Event(e) => e.time.read(cx).focus_handle(cx).is_focused(window),
            _ => false,
        })
    };
    f.sheet.update_in(f.cx, |s, window, cx| s.focus_title(window, cx));
    f.cx.dispatch_action(FocusForm);
    f.cx.run_until_parked();
    assert!(in_time(&mut f));

    // Escape leaves the field for the sheet (still focused, so its keys work).
    f.cx.simulate_keystrokes("escape");
    f.cx.run_until_parked();
    assert!(!in_time(&mut f));
    assert!(f.sheet.update_in(f.cx, |s, window, cx| s.is_focused(window, cx) && s.focus.is_focused(window)));
    f.cx.dispatch_action(FocusForm);
    f.cx.dispatch_action(LeaveField);
    assert!(!in_time(&mut f));
}

#[gpui::test]
fn title_line_height_clears_descenders_on_record_sheets(cx: &mut TestAppContext) {
    let f = open(cx, BinderRef::Fact(slug("a-secret")));
    f.cx.update(|window, cx| window.draw(cx).clear(cx));
    let (line_height, bounds_height) = f.sheet.read_with(f.cx, |s, cx| {
        let state = s.title.read(cx);
        let lh = state.line_height().expect("title input laid out");
        let bh = state.prepaint_caret_geometry().expect("title caret geometry").input_bounds().size.height;
        (lh, bh)
    });
    // `text_2xl()` at 16 px rem is 24 px; relative(1.4) gives 34 px, well above
    // the old fixed 20 px `Rems(1.25)` that sliced off `g`, `y`, `p`, `q`.
    assert!(line_height >= gpui::px(33.), "title line height {line_height:?} is too short for 24 px text");
    assert!(bounds_height >= line_height, "title box {bounds_height:?} clips its line height {line_height:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn single_line_inputs_never_clip_descenders_with_real_fonts() {
    use std::sync::Arc;

    use gpui::{AppContext as _, FontWeight, HeadlessAppContext, IntoElement, ParentElement as _, Styled as _, px, relative, size};
    use gpui_kit::component::{Sizable as _, StyledExt as _};
    use gpui_kit::component::input::{Input, InputState};
    use gpui_kit::component::v_flex;
    use gpui_wgpu::CosmicTextSystem;

    let text = Arc::new(CosmicTextSystem::new("IBM Plex Sans"));
    let renderer = gpui_kit::platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::assets::Assets), renderer);
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
        cx.set_reduce_motion(true);
    });

    struct Harness {
        heading: gpui::Entity<InputState>,
        serif: gpui::Entity<InputState>,
        tight: gpui::Entity<InputState>,
        small: gpui::Entity<InputState>,
        xsmall: gpui::Entity<InputState>,
    }

    impl gpui::Render for Harness {
        fn render(&mut self, _window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            let ui_font = gpui_kit::component::ActiveTheme::theme(&**cx).font_family.clone();
            v_flex()
                .font_family(ui_font)
                .gap_2()
                .p_4()
                .child(Input::new(&self.heading).appearance(false).large().px_0().text_2xl().font_semibold())
                .child(
                    Input::new(&self.serif)
                        .appearance(false)
                        .bordered(false)
                        .p_0()
                        .font_family("Source Serif 4")
                        .text_size(px(26.))
                        .font_weight(FontWeight::BOLD),
                )
                .child(Input::new(&self.tight).appearance(false).p_0().text_2xl().line_height(relative(0.8)))
                .child(Input::new(&self.small).small())
                .child(Input::new(&self.xsmall).xsmall())
        }
    }

    let sample = "Danglars composed psychology quip";
    let window = cx
        .open_window(size(px(800.), px(400.)), |window, cx| {
            let make = |window: &mut gpui::Window, cx: &mut gpui::App| {
                cx.new(|cx| InputState::new(window, cx).default_value(sample))
            };
            let h = Harness {
                heading: make(window, cx),
                serif: make(window, cx),
                tight: make(window, cx),
                small: make(window, cx),
                xsmall: make(window, cx),
            };
            cx.new(|_| h)
        })
        .expect("headless window");
    cx.run_until_parked();
    let window_handle = window.into();
    cx.update_window(window_handle, |_, window, cx| window.draw(cx).clear(cx)).unwrap();

    cx.update_window(window_handle, |root, window, cx| {
        let harness = root.downcast::<Harness>().unwrap().read(cx);
        let ui_font = gpui_kit::component::ActiveTheme::theme(cx).font_family.clone();
        let cases: [(&str, &gpui::Entity<InputState>, gpui::Font, gpui::Pixels); 5] = [
            (
                "text_2xl heading",
                &harness.heading,
                gpui::Font { weight: FontWeight::SEMIBOLD, ..gpui::font(ui_font.clone()) },
                px(24.),
            ),
            (
                "Source Serif 4 26px",
                &harness.serif,
                gpui::Font { weight: FontWeight::BOLD, ..gpui::font("Source Serif 4") },
                px(26.),
            ),
            ("tight line_height override", &harness.tight, gpui::font(ui_font.clone()), px(24.)),
            ("small input", &harness.small, gpui::font(ui_font.clone()), px(14.)),
            ("xsmall input", &harness.xsmall, gpui::font(ui_font), px(12.)),
        ];
        for (label, entity, font, font_size) in cases {
            let state = entity.read(cx);
            let lh = state.line_height().expect("laid out");
            let bh = state.prepaint_caret_geometry().expect("caret geometry").input_bounds().size.height;
            let font_id = window.text_system().resolve_font(&font);
            let ascent = window.text_system().ascent(font_id, font_size);
            let descent = window.text_system().descent(font_id, font_size).abs();
            let needed = (ascent + descent).ceil();
            assert!(lh >= needed, "{label}: line_height {lh:?} < ascent+descent {needed:?}");
            assert!(bh >= lh, "{label}: input bounds height {bh:?} < line_height {lh:?}");
        }
    })
    .unwrap();
}

#[gpui::test]
fn responsive_metadata_keeps_the_path_and_provenance(cx: &mut TestAppContext) {
    use gpui::{px, size};
    let f = open(cx, BinderRef::Event(slug("the-wedding")));
    f.cx.simulate_resize(size(px(320.), px(640.)));
    f.cx.run_until_parked();
    for id in ["record-file", "record-provenance"] {
        let bounds = f.cx.debug_bounds(id).unwrap();
        assert!(bounds.size.width > px(0.) && bounds.right() <= px(320.), "{bounds:?}");
    }
}
