//! Import document… in the workspace: the split view's rules and result,
//! Import as one commit opening the first new scene, Cancel, errors in the
//! status bar, and the commands in the palette.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, Focusable as _, TestAppContext, VisualTestContext};
use longhand_core::Project;
use longhand_core::export::{self, ManuscriptOptions};
use longhand_core::import::split::{ChapterRule, SplitRules};
use longhand_core::levels::Levels;
use longhand_core::manuscript::{Book, BookOptions};

use super::{head_summary, setup_with_root};
use crate::binder::BinderRef;
use crate::import::view::ImportView;
use crate::workspace::Workspace;

const DRAFT: &str = "\
# Chapter One: Arrival

The ship came in on the evening tide.

* * *

Mara walked the quay until the lamps were lit.

# Chapter Two

## The Letter

Hale wrote at night, by a single candle.

## The Answer

No reply came.
";

fn commit_count(root: &Path) -> usize {
    let repo = gix::open(root).unwrap();
    repo.head_commit().unwrap().ancestors().all().unwrap().count()
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()))
}

fn info(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.info.as_ref().map(|(m, _)| m.to_string()))
}

/// Run Import document… by its previous name in the palette and pick `file`.
fn import_file(file: &Path, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_input("import manuscript");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths(), "asks for the manuscript");
    let file = file.to_path_buf();
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.files && !options.directories);
        Some(vec![file])
    });
    cx.run_until_parked();
}

fn view(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<ImportView> {
    workspace.read_with(cx, |ws, _| ws.import_view().expect("the split view is open"))
}

fn write_draft(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

#[gpui::test]
fn rules_change_the_result_and_import_is_one_commit(cx: &mut TestAppContext) {
    let (dir, root, workspace, cx) = setup_with_root(cx);
    let commits = commit_count(&root);
    import_file(&write_draft(dir.path(), "Draft.md", DRAFT), cx);

    let view = view(&workspace, cx);
    workspace.read_with(cx, |ws, cx| {
        let open = ws.pane.open.as_ref().unwrap();
        assert_eq!(open.target, BinderRef::Import);
        assert_eq!(ws.title_of(&open.target).as_deref(), Some("Import: Draft.md"), "the view's title");
        let rules = view.read(cx).rules(cx);
        assert_eq!(rules.chapter, ChapterRule::Heading(1), "guessed from the headings");
        assert!(rules.scene_at_breaks && rules.scene_at_headings && !rules.scene_at_page_breaks);
        let plan = view.read(cx).plan();
        assert_eq!(crate::import::totals(plan, &Levels::default()), "2 chapters, 4 scenes, 28 words");
        let titles: Vec<_> = plan.chapters[1].scenes.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["The Letter", "The Answer"]);
    });

    // Without scene breaks, the first chapter is one scene.
    view.update_in(cx, |view, window, cx| {
        let rules = SplitRules { scene_at_breaks: false, ..view.rules(cx) };
        view.set_rules(&rules, window, cx);
    });
    view.read_with(cx, |view, _| {
        assert_eq!(crate::import::totals(view.plan(), &Levels::default()), "2 chapters, 3 scenes, 28 words");
        assert_eq!(view.plan().chapters[0].scenes[0].title, "Chapter One: Arrival", "its only scene has its title");
    });

    // A pattern that matches nothing leaves the text before any chapter,
    // with a warning; back to headings.
    view.update_in(cx, |view, window, cx| {
        let rules = SplitRules { chapter: ChapterRule::Pattern("Part #".into()), ..view.rules(cx) };
        view.set_rules(&rules, window, cx);
    });
    view.read_with(cx, |view, cx| {
        assert_eq!(view.rules(cx).chapter, ChapterRule::Pattern("Part #".into()));
        assert!(!view.plan().warnings.is_empty(), "{:?}", view.plan());
    });
    assert!(cx.debug_bounds("import-warnings").is_some());
    view.update_in(cx, |view, window, cx| {
        let rules = SplitRules { chapter: ChapterRule::Heading(1), ..view.rules(cx) };
        view.set_rules(&rules, window, cx);
    });

    // Ctrl+Enter imports: after the project's chapter, as one commit, with
    // the first new scene open.
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert_eq!(head_summary(&root), "Imported 3 scenes from Draft.md");
    assert_eq!(commit_count(&root), commits + 1, "one commit");
    let project = Project::open(&root).unwrap();
    let chapters: Vec<_> = project.chapters().collect();
    let titles: Vec<_> = chapters.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Chapter 1", "Chapter One: Arrival", "Chapter Two"]);
    let first = project.structure.documents_in(&chapters[1].id).next().unwrap().clone();
    let scene = fs::read_to_string(root.join(format!("manuscript/scenes/{first}.html"))).unwrap();
    assert!(scene.contains("The ship came in") && scene.contains("Mara walked the quay"), "{scene}");
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.import_view().is_none(), "the view closed");
        assert_eq!(ws.open_document_id(), Some(&first), "the first new scene is open");
        let selected = ws.binder.read(cx).selected_item().map(|i| i.id.to_string());
        assert_eq!(selected, Some(format!("scene:{first}")), "and shown in the binder");
        assert_eq!(ws.project.chapters().count(), 3);
    });
    assert_eq!(info(&workspace, cx).as_deref(), Some("Imported 3 scenes from Draft.md"));
    assert_eq!(notice(&workspace, cx), None);
}

#[gpui::test]
fn the_writers_edits_are_committed_before_the_import(cx: &mut TestAppContext) {
    let (dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("The writer's own words.");
    let commits = commit_count(&root);
    import_file(&write_draft(dir.path(), "Draft.markdown", DRAFT), cx);
    // Enter, with the view itself focused, imports.
    cx.update(|window, cx| {
        let view = workspace.read(cx).import_view().unwrap();
        assert!(view.focus_handle(cx).is_focused(window), "the view has the keyboard");
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(commit_count(&root), commits + 2, "the writer's edits, then the import");
    assert_eq!(head_summary(&root), "Imported 4 scenes from Draft.markdown");
    let repo = gix::open(&root).unwrap();
    let head = repo.head_commit().unwrap();
    let message = head.message_raw().unwrap().to_string();
    assert!(!message.contains("untitled-scene.md"), "the import's commit has only its files: {message}");
}

#[gpui::test]
fn arrows_on_a_focused_radio_choose_the_rule(cx: &mut TestAppContext) {
    let (dir, _root, workspace, cx) = setup_with_root(cx);
    import_file(&write_draft(dir.path(), "Draft.txt", DRAFT), cx);
    let view = view(&workspace, cx);
    // Ctrl+Alt+F goes to the rules (the pattern), Shift+Tab to the
    // chapter rule's choices, where Down chooses the next.
    cx.simulate_keystrokes("ctrl-alt-f");
    cx.run_until_parked();
    cx.update(|window, _| {
        assert!(window.context_stack().last().is_some_and(|c| c.contains("Input")), "in the pattern")
    });
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    view.read_with(cx, |view, cx| assert_eq!(view.rules(cx).chapter, ChapterRule::Heading(2)));
    // Escape cancels from anywhere in the view.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.import_view().is_none()));
}

#[gpui::test]
fn cancel_goes_back_and_writes_nothing(cx: &mut TestAppContext) {
    let (dir, root, workspace, cx) = setup_with_root(cx);
    let commits = commit_count(&root);
    let before = fs::read_to_string(root.join("manuscript/structure.toml")).ok();
    import_file(&write_draft(dir.path(), "Draft.md", DRAFT), cx);
    view(&workspace, cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert!(ws.import_view().is_none() && ws.import.is_none());
        assert_eq!(ws.open_document_id().map(|s| s.as_str()), Some("untitled-scene"), "the scene open before");
        assert_eq!(ws.project.chapters().count(), 1);
    });
    assert_eq!(fs::read_to_string(root.join("manuscript/structure.toml")).ok(), before);
    assert_eq!(commit_count(&root), commits);
    assert_eq!(notice(&workspace, cx), None);
}

#[gpui::test]
fn unreadable_manuscripts_are_reported(cx: &mut TestAppContext) {
    let (dir, _root, workspace, cx) = setup_with_root(cx);
    import_file(&write_draft(dir.path(), "Draft.docx", "not a zip file"), cx);
    let notice_text = notice(&workspace, cx).expect("the error is in the status bar");
    assert!(notice_text.starts_with("Couldn't read Draft.docx: this isn't a DOCX file"), "{notice_text}");
    workspace.read_with(cx, |ws, _| assert!(ws.import_view().is_none()));

    import_file(&write_draft(dir.path(), "Draft.odt", "PK"), cx);
    let notice_text = notice(&workspace, cx).unwrap();
    assert!(notice_text.starts_with("Couldn't read Draft.odt: this isn't an ODT file"), "{notice_text}");

    import_file(&dir.path().join("Missing.md"), cx);
    let notice_text = notice(&workspace, cx).unwrap();
    assert!(notice_text.starts_with("Couldn't read Missing.md: "), "{notice_text}");
}

#[gpui::test]
fn a_docx_longhand_exported_imports_back(cx: &mut TestAppContext) {
    round_trip(cx, "docx", export::docx);
}

#[gpui::test]
fn an_odt_longhand_exported_imports_back(cx: &mut TestAppContext) {
    round_trip(cx, "ODT", export::odt);
}

fn round_trip(
    cx: &mut TestAppContext,
    extension: &str,
    write: fn(&Book, &ManuscriptOptions) -> longhand_core::Result<Vec<u8>>,
) {
    let (dir, root, workspace, cx) = setup_with_root(cx);
    // A manuscript of two chapters, exported as Standard Manuscript Format.
    let source = Project::create(dir.path().join("source"), "Harbour").unwrap();
    let mut source = source;
    let chapter = source.chapters().next().unwrap().id.clone();
    let scene = source.structure.documents().next().unwrap().clone();
    source.save_document_prose(&scene, "The ship came in on the *evening* tide.").unwrap();
    source.insert_document_with(&chapter, 1, "Second", "Mara walked the quay.", |_| {}).unwrap();
    let second = source.create_chapter("The Admiralty").unwrap();
    source.insert_document_with(&second, 0, "Audience", "Hale kept her waiting.", |_| {}).unwrap();
    let book = Book::from_project(&source, None, &BookOptions::default()).unwrap();
    let bytes = write(&book, &ManuscriptOptions::default()).unwrap();
    let file = dir.path().join(format!("Harbour.{extension}"));
    fs::write(&file, bytes).unwrap();

    import_file(&file, cx);
    let view = view(&workspace, cx);
    view.read_with(cx, |view, _| {
        let plan = view.plan();
        let chapters: Vec<_> = plan.chapters.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(chapters, ["Chapter 1", "The Admiralty"]);
        let last = &plan.chapters[plan.chapters.len() - 2];
        assert_eq!(last.scenes.len(), 2, "the scene break splits the first chapter");
        assert!(last.scenes[0].prose.contains("*evening*"), "italics kept: {}", last.scenes[0].prose);
    });
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(head_summary(&root).starts_with("Imported "), "{}", head_summary(&root));
}

#[gpui::test]
fn import_commands_are_in_the_palette(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup_with_root(cx);
    cx.update(|_, cx| {
        let commands = crate::commands::all(cx);
        let title = |name: &str| commands.iter().find(|c| c.name == name).map(|c| c.title.to_string());
        assert_eq!(title("workspace::ImportManuscript").as_deref(), Some("Import document…"));
        assert_eq!(title("longhand::ImportScrivener").as_deref(), Some("Import Scrivener project…"));
        assert_eq!(title("import_view::Import").as_deref(), Some("Import: use these chapters"));
        assert_eq!(title("import_view::ScrollDown"), None, "keys only");
    });
}

#[gpui::test]
fn f1_in_the_view_opens_its_section(cx: &mut TestAppContext) {
    let (dir, _root, workspace, cx) = setup_with_root(cx);
    import_file(&write_draft(dir.path(), "Draft.md", DRAFT), cx);
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| match &ws.pane.open.as_ref().unwrap().doc {
        crate::workspace::Doc::Manual(view) => assert_eq!(view.read(cx).location(), "export.md#importing-a-manuscript"),
        _ => panic!("the manual isn't open"),
    });
}

mod documents;
