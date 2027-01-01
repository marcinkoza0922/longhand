//! Release-mode GPUI performance and memory benchmark (ignored test).
//! `LONGHAND_PERF_PROJECT=/path/to/project cargo nextest run --release -p longhand --run-ignored only --no-capture perf_bench`
//! times a temporary copy of the optional project, excluding its history and exports.
#![expect(clippy::unwrap_used, reason = "benchmark harness; a panic is its failure report")]

#[path = "../../longhand-core/examples/perf/report.rs"]
mod report;

use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AppContext as _, Entity, HeadlessAppContext, px, size};
use gpui_wgpu::CosmicTextSystem;
use longhand_core::export::archive;
use longhand_core::{Project, Slug, sample};

use crate::app::{LonghandApp, WatchFiles};
use crate::binder::{BinderRef, ManuscriptView, StoryView};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn read_mem_mb() -> (f64, f64, f64, f64) {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return (0.0, 0.0, 0.0, 0.0);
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
    (parse_kb("VmRSS:"), parse_kb("RssAnon:"), parse_kb("RssFile:"), parse_kb("VmHWM:"))
}

fn print_mem(tag: &str) {
    let (rss, anon, file, hwm) = read_mem_mb();
    println!("  [MEM] {tag:<34} RSS={rss:6.1} MB (Anon={anon:6.1}, File={file:5.1}, HWM={hwm:6.1})");
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn stats_ms(samples: &[Duration]) -> (f64, f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut vals: Vec<f64> = samples.iter().map(|d| ms(*d)).collect();
    vals.sort_by(|a, b| a.total_cmp(b));
    let avg = vals.iter().sum::<f64>() / (vals.len() as f64);
    let p95_ix = ((vals.len() * 95) / 100).min(vals.len() - 1);
    let p95 = vals.get(p95_ix).copied().unwrap_or(0.0);
    let max = vals.last().copied().unwrap_or(0.0);
    (avg, p95, max)
}

fn draw_frame(cx: &mut HeadlessAppContext, window: gpui::AnyWindowHandle) -> Duration {
    let t0 = Instant::now();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx)).unwrap();
    t0.elapsed()
}

fn run_project_bench(label: &str, project_root: &Path, cx: &mut HeadlessAppContext) {
    println!("\n================ {label} ================");
    let t0 = Instant::now();
    let project = Project::open(project_root).unwrap();
    let open_dur = t0.elapsed();
    let mut report = report::Report::new(label, &project);
    report.timings("open", &[open_dur]);
    let scene_ids: Vec<Slug> = project.structure.documents().cloned().collect();
    let longest_scene = project
        .documents()
        .max_by_key(|(_, s)| s.prose().len())
        .map(|(id, _)| id.clone())
        .unwrap();
    let normal_scene = scene_ids.first().cloned().unwrap();
    let first_entity = project.entities().next().map(|(id, _)| id.clone());
    println!(
        "  Project::open:                    {:7.2} ms  (scenes={})",
        ms(open_dur),
        scene_ids.len()
    );
    print_mem("after Project::open");

    let ws_slot: std::rc::Rc<std::cell::RefCell<Option<Entity<Workspace>>>> = Default::default();
    let t0 = Instant::now();
    let window = cx
        .open_window(size(px(1280.), px(820.)), {
            let ws_slot = ws_slot.clone();
            move |window, cx| {
                let ws = cx.new(|cx| Workspace::with_ui_state(project, UiStateStore::none(), window, cx));
                *ws_slot.borrow_mut() = Some(ws.clone());
                cx.new(|cx| gpui_kit::base::Root::new(ws, window, cx))
            }
        })
        .unwrap();
    let ws_new_dur = t0.elapsed();
    let window: gpui::AnyWindowHandle = window.into();
    let ws = ws_slot.borrow_mut().take().unwrap();
    cx.update_window(window, |_, window, _| window.activate_window()).unwrap();

    let first_draw = draw_frame(cx, window);
    report.timings("workspace", &[ws_new_dur]);
    report.timings("first_draw", &[first_draw]);
    println!("  Workspace::new (open_window):     {:7.2} ms", ms(ws_new_dur));
    println!("  Workspace first draw:             {:7.2} ms", ms(first_draw));
    print_mem("after Workspace first draw");

    // Open normal scene (if not already open, open second scene)
    let second_scene = scene_ids.get(1).cloned().unwrap_or_else(|| normal_scene.clone());
    let t0 = Instant::now();
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.open_item_for_perf(BinderRef::Document(second_scene.clone()), true, window, cx));
    })
    .unwrap();
    let open_normal_logic = t0.elapsed();
    let open_normal_draw = draw_frame(cx, window);
    println!(
        "  Open normal scene (cold):         {:7.2} ms logic + {:7.2} ms draw = {:7.2} ms",
        ms(open_normal_logic),
        ms(open_normal_draw),
        ms(open_normal_logic + open_normal_draw),
    );

    // Type 30 chars in normal scene
    let mut type_normal = Vec::with_capacity(30);
    for ch in "The tide came in very quickly.".chars() {
        let key = if ch == ' ' { "space".to_owned() } else { ch.to_lowercase().to_string() };
        let ks = gpui::Keystroke {
            key,
            key_char: Some(ch.to_string()),
            modifiers: gpui::Modifiers { shift: ch.is_uppercase(), ..Default::default() },
        };
        let t0 = Instant::now();
        cx.update_window(window, |_, window, cx| {
            window.dispatch_keystroke(ks.clone(), cx);
        })
        .unwrap();
        let _ = draw_frame(cx, window);
        type_normal.push(t0.elapsed());
    }
    let (avg, p95, max) = stats_ms(&type_normal);
    println!("  Type 30 chars (normal scene):     avg={avg:6.2} ms  p95={p95:6.2} ms  max={max:6.2} ms");

    // Open longest scene (cold)
    let t0 = Instant::now();
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.open_item_for_perf(BinderRef::Document(longest_scene.clone()), true, window, cx));
    })
    .unwrap();
    let open_long_logic = t0.elapsed();
    let open_long_draw = draw_frame(cx, window);
    println!(
        "  Open longest scene (cold):        {:7.2} ms logic + {:7.2} ms draw = {:7.2} ms",
        ms(open_long_logic),
        ms(open_long_draw),
        ms(open_long_logic + open_long_draw),
    );
    print_mem("after longest scene open");

    // Type 30 chars in longest scene
    let mut type_long_dispatch = Vec::with_capacity(30);
    let mut type_long_park = Vec::with_capacity(30);
    let mut type_long_draw = Vec::with_capacity(30);
    let mut type_long = Vec::with_capacity(30);
    for ch in "Rain hammered on the wet quay.".chars() {
        let key = if ch == ' ' { "space".to_owned() } else { ch.to_lowercase().to_string() };
        let ks = gpui::Keystroke {
            key,
            key_char: Some(ch.to_string()),
            modifiers: gpui::Modifiers { shift: ch.is_uppercase(), ..Default::default() },
        };
        let t0 = Instant::now();
        cx.update_window(window, |_, window, cx| {
            window.dispatch_keystroke(ks.clone(), cx);
        })
        .unwrap();
        let t1 = Instant::now();
        cx.run_until_parked();
        let t2 = Instant::now();
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx)).unwrap();
        let t3 = Instant::now();
        type_long_dispatch.push(t1 - t0);
        type_long_park.push(t2 - t1);
        type_long_draw.push(t3 - t2);
        type_long.push(t3 - t0);
    }
    let (avg, p95, max) = stats_ms(&type_long);
    let (d_avg, _, _) = stats_ms(&type_long_dispatch);
    let (p_avg, _, _) = stats_ms(&type_long_park);
    let (r_avg, _, _) = stats_ms(&type_long_draw);
    println!("  Type 30 chars (longest scene):    avg={avg:6.2} ms  p95={p95:6.2} ms  max={max:6.2} ms  (dispatch={d_avg:.2} park={p_avg:.2} draw={r_avg:.2})");

    // Cursor movement 30x in longest scene
    let mut move_long_dispatch = Vec::with_capacity(30);
    let mut move_long_draw = Vec::with_capacity(30);
    let mut move_long = Vec::with_capacity(30);
    let left_ks = gpui::Keystroke::parse("left").unwrap();
    for _ in 0..30 {
        let t0 = Instant::now();
        cx.update_window(window, |_, window, cx| {
            window.dispatch_keystroke(left_ks.clone(), cx);
        })
        .unwrap();
        let t1 = Instant::now();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx)).unwrap();
        let t2 = Instant::now();
        move_long_dispatch.push(t1 - t0);
        move_long_draw.push(t2 - t1);
        move_long.push(t2 - t0);
    }
    let (avg, p95, max) = stats_ms(&move_long);
    let (d_avg, _, _) = stats_ms(&move_long_dispatch);
    let (r_avg, _, _) = stats_ms(&move_long_draw);
    println!("  Cursor left 30x (longest scene):  avg={avg:6.2} ms  p95={p95:6.2} ms  max={max:6.2} ms  (dispatch={d_avg:.2} draw={r_avg:.2})");

    // Resume normal scene (warm from `kept`)
    let t0 = Instant::now();
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.open_item_for_perf(BinderRef::Document(second_scene.clone()), true, window, cx));
    })
    .unwrap();
    let resume_logic = t0.elapsed();
    let resume_draw = draw_frame(cx, window);
    println!(
        "  Resume kept scene (warm):         {:7.2} ms logic + {:7.2} ms draw = {:7.2} ms",
        ms(resume_logic),
        ms(resume_draw),
        ms(resume_logic + resume_draw),
    );

    // Open entity sheet (cold) and resume (warm)
    if let Some(entity_id) = first_entity {
        let t0 = Instant::now();
        cx.update_window(window, |_, window, cx| {
            ws.update(cx, |ws, cx| ws.open_item_for_perf(BinderRef::Entity(entity_id.clone()), true, window, cx));
        })
        .unwrap();
        let logic = t0.elapsed();
        let draw = draw_frame(cx, window);
        println!(
            "  Open entity sheet (cold):         {:7.2} ms logic + {:7.2} ms draw = {:7.2} ms",
            ms(logic),
            ms(draw),
            ms(logic + draw),
        );
    }

    // Switch through planning & story views
    let views = [
        ("Corkboard", BinderRef::Manuscript(ManuscriptView::Corkboard)),
        ("Outline", BinderRef::Manuscript(ManuscriptView::Outline)),
        ("Threads", BinderRef::Manuscript(ManuscriptView::Threads)),
        ("Reading", BinderRef::Manuscript(ManuscriptView::Reading)),
        ("Timeline", BinderRef::View(StoryView::Timeline)),
        ("Knowledge", BinderRef::View(StoryView::Knowledge)),
        ("Issues", BinderRef::View(StoryView::Issues)),
        ("Progress", BinderRef::View(StoryView::Progress)),
    ];
    for (name, target) in views {
        let t0 = Instant::now();
        cx.update_window(window, |_, window, cx| {
            ws.update(cx, |ws, cx| ws.open_item_for_perf(target, true, window, cx));
        })
        .unwrap();
        let logic = t0.elapsed();
        let draw = draw_frame(cx, window);
        report.timings(name, &[logic + draw]);
        println!("  View {name:<12}                 {:7.2} ms logic + {:7.2} ms draw = {:7.2} ms",
            ms(logic), ms(draw), ms(logic + draw));
    }
    print_mem("after all views");

    // Open 20 distinct scenes to populate `kept`
    let count = scene_ids.len().min(20);
    let t0 = Instant::now();
    for sid in scene_ids.iter().take(count) {
        cx.update_window(window, |_, window, cx| {
            ws.update(cx, |ws, cx| ws.open_item_for_perf(BinderRef::Document(sid.clone()), true, window, cx));
        })
        .unwrap();
        let _ = draw_frame(cx, window);
    }
    println!(
        "  Open {count} scenes sequentially:      {:7.2} ms total ({:.2} ms/scene)",
        ms(t0.elapsed()),
        ms(t0.elapsed()) / (count as f64)
    );
    print_mem("after 20 scenes (kept full)");

    // Clean single-frame typing & cursor movement: in `GpuiMode::Test`,
    // `update_window` flushes effects and automatically runs 1 `window.draw(cx)`
    // whenever the window is invalidated, so `dispatch_keystroke` alone times
    // keystroke dispatch + state updates + 1 real frame draw.
    cx.update_window(window, |_, window, cx| {
        ws.update(cx, |ws, cx| ws.open_item_for_perf(BinderRef::Document(longest_scene.clone()), true, window, cx));
    })
    .unwrap();
    let mut real_type_dispatch = Vec::with_capacity(30);
    let mut real_type_draw = Vec::with_capacity(30);
    let mut real_type = Vec::with_capacity(30);
    for ch in "Rain hammered on the wet quay.".chars() {
        let key = if ch == ' ' { "space".to_owned() } else { ch.to_lowercase().to_string() };
        let ks = gpui::Keystroke {
            key,
            key_char: Some(ch.to_string()),
            modifiers: gpui::Modifiers { shift: ch.is_uppercase(), ..Default::default() },
        };
        let t0 = Instant::now();
        let mut t1 = t0;
        cx.update_window(window, |_, window, cx| {
            window.dispatch_keystroke(ks.clone(), cx);
            t1 = Instant::now();
        })
        .unwrap();
        let t2 = Instant::now();
        real_type_dispatch.push(t1 - t0);
        real_type_draw.push(t2 - t1);
        real_type.push(t2 - t0);
    }
    let (avg, p95, max) = stats_ms(&real_type);
    let (d_avg, _, _) = stats_ms(&real_type_dispatch);
    let (r_avg, _, _) = stats_ms(&real_type_draw);
    println!("  [Real 1-draw] Type 30x (longest): avg={avg:6.2} ms  p95={p95:6.2} ms  max={max:6.2} ms  (input={d_avg:.2} flush+draw={r_avg:.2})");
    let mut real_move_dispatch = Vec::with_capacity(30);
    let mut real_move_draw = Vec::with_capacity(30);
    let mut real_move = Vec::with_capacity(30);
    for _ in 0..30 {
        let t0 = Instant::now();
        let mut t1 = t0;
        cx.update_window(window, |_, window, cx| {
            window.dispatch_keystroke(left_ks.clone(), cx);
            t1 = Instant::now();
        })
        .unwrap();
        let t2 = Instant::now();
        real_move_dispatch.push(t1 - t0);
        real_move_draw.push(t2 - t1);
        real_move.push(t2 - t0);
    }
    let (avg, p95, max) = stats_ms(&real_move);
    let (d_avg, _, _) = stats_ms(&real_move_dispatch);
    let (r_avg, _, _) = stats_ms(&real_move_draw);
    println!("  [Real 1-draw] Left 30x (longest): avg={avg:6.2} ms  p95={p95:6.2} ms  max={max:6.2} ms  (input={d_avg:.2} flush+draw={r_avg:.2})");

    // A body style gives every paragraph rich runs. Inserting near the
    // beginning shifts the byte offsets of nearly all of them.
    let editor = cx.update(|cx| ws.read(cx).document_editor().unwrap().clone());
    let before = cx.update(|cx| editor.read(cx).text_str().len());
    let mut properties = longhand_core::draft::Properties::default();
    assert!(properties.set("first", "12"));
    assert!(properties.set("size", "14"));
    let body = longhand_core::draft::Style { name: "Body".into(), paragraph: true, properties };
    let styles = [("body".into(), body)].into();
    let t0 = Instant::now();
    cx.update_window(window, |_, window, cx| {
        editor.update(cx, |e, cx| {
            e.set_styles(&styles, cx);
            e.focus_at(0, window, cx);
        });
    })
    .unwrap();
    println!("  Apply body style (longest):       {:7.2} ms", ms(t0.elapsed()));
    let mut styled = Vec::new();
    let phrase = "a light on the water";
    for ch in phrase.chars() {
        let key = if ch == ' ' { "space".to_owned() } else { ch.to_string() };
        let ks = gpui::Keystroke { key, key_char: Some(ch.to_string()), modifiers: Default::default() };
        let t0 = Instant::now();
        cx.update_window(window, |_, window, cx| window.dispatch_keystroke(ks, cx)).unwrap();
        styled.push(t0.elapsed());
    }
    assert_eq!(cx.update(|cx| editor.read(cx).text_str().len()), before + phrase.len());
    let (avg, p95, max) = stats_ms(&styled);
    println!("  [Real 1-draw] Type with style:    avg={avg:6.2} ms  p95={p95:6.2} ms  max={max:6.2} ms");
    drop(editor);
    report.timings("typing", &real_type);
    report.timings("cursor", &real_move);
    report.timings("styled_typing", &styled);

    // Close window
    cx.update_window(window, |_, window, _| window.remove_window()).unwrap();
    drop(ws);
    cx.run_until_parked();
    print_mem("after closing window");
    report.finish();
}

#[test]
#[ignore = "profiling benchmark; run with --release --run-ignored only --no-capture"]
fn profile_app() {
    print_mem("process start");
    let t0 = Instant::now();
    let text = Arc::new(CosmicTextSystem::new("IBM Plex Sans"));
    let text_dur = t0.elapsed();
    println!("  CosmicTextSystem::new:            {:7.2} ms", ms(text_dur));

    let t0 = Instant::now();
    let renderer = gpui_kit::platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::assets::Assets), renderer);
    cx.allow_parking();
    let ctx_dur = t0.elapsed();
    println!("  HeadlessAppContext::new:          {:7.2} ms", ms(ctx_dur));
    print_mem("after platform init");

    let t0 = Instant::now();
    cx.update(gpui_kit::init);
    let kit_dur = t0.elapsed();
    let t0 = Instant::now();
    cx.update(|cx| {
        crate::app::init(cx);
        // The benchmark dispatches printable keys as text. Don't depend
        // on the writer's modal preset or change their saved settings.
        if cx.global::<crate::config::Config>().keymap.preset != crate::config::Preset::Standard {
            cx.global_mut::<crate::config::Config>().keymap.preset = crate::config::Preset::Standard;
            crate::keymap::reload(cx);
        }
        cx.set_reduce_motion(true);
        cx.remove_global::<WatchFiles>();
    });
    let app_init_dur = t0.elapsed();
    println!("  gpui_kit::init:                   {:7.2} ms", ms(kit_dur));
    println!("  app::init (fonts+theme+keys+menu):{:7.2} ms", ms(app_init_dur));
    print_mem("after app::init");

    // Welcome screen
    let t0 = Instant::now();
    let welcome_win = cx
        .open_window(size(px(1280.), px(820.)), move |window, cx| {
            let app = cx.new(|cx| LonghandApp::start(crate::app::Startup::Welcome, window, cx));
            cx.new(|cx| gpui_kit::base::Root::new(app, window, cx))
        })
        .unwrap();
    let welcome_new = t0.elapsed();
    let welcome_win: gpui::AnyWindowHandle = welcome_win.into();
    let welcome_draw = draw_frame(&mut cx, welcome_win);
    println!("  Welcome window new:               {:7.2} ms", ms(welcome_new));
    println!("  Welcome first draw:               {:7.2} ms", ms(welcome_draw));
    print_mem("after Welcome screen");
    cx.update_window(welcome_win, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();

    // Sample project
    let tmp = tempfile::tempdir().unwrap();
    let sample_dir = tmp.path().join("sample");
    sample::create_with_problems(&sample_dir).unwrap();
    let rounds = env::var("LONGHAND_PERF_ROUNDS").map_or(1, |s| s.parse::<usize>().expect("positive repeat count"));
    assert!(rounds > 0);
    let repeat = |cx: &mut HeadlessAppContext, label: &str, path: &Path| {
        let snapshot_dir = tempfile::tempdir().unwrap();
        let snapshot = snapshot_dir.path().join("benchmark.longhand.zip");
        let summary = archive::write(path, &snapshot, archive::ArchiveOptions::default()).unwrap();
        assert!(summary.skipped.is_empty(), "benchmark copy skipped {:?}", summary.skipped);
        for _ in 0..rounds {
            let trial = tempfile::tempdir().unwrap();
            let copy = archive::unpack(&snapshot, &trial.path().join("project")).unwrap();
            run_project_bench(label, &copy, cx);
        }
    };
    let large = env::var_os("LONGHAND_PERF_PROJECT").map(PathBuf::from);
    report::begin(1 + usize::from(large.is_some()), rounds);
    repeat(&mut cx, "Sample Novel (Harbour)", &sample_dir);

    // Typing, switching scenes and closing the workspace can save edits.
    // Snapshot the project outside the measured interval.
    if let Some(path) = large {
        repeat(&mut cx, "Large Novel", &path);
    }
    report::end();
}
