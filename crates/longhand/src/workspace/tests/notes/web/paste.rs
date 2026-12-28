//! Explicit folder paste through the binder and the local bookmark dialog.

use super::*;
use crate::config::{Config, Preset};
use gpui::{ClipboardEntry, ClipboardItem, ExternalPaths, Image};
use crate::workspace::notes::web_form::FolderReads;

const ADDRESS: &str = "HTTPS://Example.test:443/harbor%20map#Old";

fn focus_tree(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    ws.update_in(cx, |ws, window, cx| ws.binder.update(cx, |tree, cx| tree.focus(window, cx)));
}

fn reads(cx: &mut VisualTestContext) -> usize {
    cx.update(|_, cx| cx.global::<FolderReads>().0)
}

#[gpui::test]
fn folder_paste_in_each_preset(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("A/Page.md", "")], cx);
    cx.update(|_, cx| cx.set_global(FolderReads(0)));
    fs::create_dir_all(root.join("research/B")).unwrap();
    fs::write(root.join("research/B/Map.md"), "").unwrap();
    refresh(&ws, cx);
    select(&ws, &BinderRef::Note(NotePath::page_path("research/B/Map.md").unwrap()), cx);
    let folder = BinderRef::NoteFolder(path("A"));
    let mut count = 0;
    for (preset, name) in [(Preset::Standard, "Standard"), (Preset::Helix, "Helix"), (Preset::Vim, "Vim")] {
        cx.update(|_, cx| {
            cx.global_mut::<Config>().keymap.preset = preset;
            crate::keymap::reload(cx);
        });
        cx.write_to_clipboard(ClipboardItem::new_string(format!("  {ADDRESS}\n")));
        select(&ws, &note("A/Page.md"), cx);
        focus_tree(&ws, cx);
        cx.simulate_keystrokes("ctrl-v");
        cx.run_until_parked();
        assert_eq!(reads(cx), count);
        ws.update_in(cx, |ws, window, cx| ws.binder_filter.update(cx, |input, cx| input.focus(window, cx)));
        cx.simulate_keystrokes("ctrl-v");
        cx.run_until_parked();
        assert_eq!(reads(cx), count);
        assert!(ws.read_with(cx, |ws, cx| ws.binder_filter.read(cx).value().contains(ADDRESS)));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        click_menu("binder-row-research-folder:B", false, "menu-item-Paste web address…", cx);
        count += 1;
        assert_eq!(reads(cx), count);
        let file = format!("research/B/{name}.md");
        assert!(!root.join(&file).exists());
        answer(name, cx);
        assert!(read(&root, &file).contains(ADDRESS));
        select(&ws, &folder, cx);
        focus_tree(&ws, cx);
        cx.simulate_keystrokes("ctrl-v");
        cx.run_until_parked();
        count += 1;
        assert_eq!(reads(cx), count);
        let file = format!("notes/A/{name}.md");
        assert!(!root.join(&file).exists());
        answer(name, cx);
        assert!(read(&root, &file).contains(ADDRESS));
        assert!(cx.opened_url().is_none());
    }
}

#[gpui::test]
fn folder_paste_manual_fallback(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("A/Page.md", "")], cx);
    cx.update(|_, cx| cx.set_global(FolderReads(0)));
    select(&ws, &BinderRef::NoteFolder(path("A")), cx);
    focus_tree(&ws, cx);
    let string = ClipboardEntry::from(ADDRESS.to_owned());
    let file = ClipboardEntry::ExternalPaths(ExternalPaths(vec![PathBuf::from(ADDRESS)].into()));
    let image = ClipboardEntry::Image(Image::empty());
    let mut invalid = vec![
        vec![], vec![file.clone()], vec![image.clone()], vec![string.clone(), file],
        vec![image, string.clone()], vec![string, ClipboardEntry::from(String::new())],
    ];
    for value in [
        String::new(), "https:/bad".into(), format!("See {ADDRESS}"), format!("<a href=\"{ADDRESS}\">Map</a>"),
        format!("{ADDRESS}{}", "x".repeat(8192)), format!("{ADDRESS}{}", "é".repeat(2000)),
    ] {
        invalid.push(vec![value.into()]);
    }
    for (index, entries) in invalid.into_iter().enumerate() {
        cx.write_to_clipboard(ClipboardItem { entries });
        cx.simulate_keystrokes("ctrl-v");
        cx.run_until_parked();
        assert_eq!(reads(cx), index + 1);
        cx.write_to_clipboard(ClipboardItem::new_string(ADDRESS.into()));
        cx.simulate_keystrokes("ctrl-v");
        assert_eq!(reads(cx), index + 1);
        cx.simulate_keystrokes("tab");
        answer(&format!("Map{index}"), cx);
        assert!(read(&root, &format!("notes/A/Map{index}.md")).contains(ADDRESS));
        select(&ws, &BinderRef::NoteFolder(path("A")), cx);
        focus_tree(&ws, cx);
    }
}

#[gpui::test]
fn folder_paste_discards_stale_reads(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("A/Page.md", ""), ("B/Page.md", "")], cx);
    cx.update(|_, cx| cx.set_global(FolderReads(0)));
    cx.write_to_clipboard(ClipboardItem::new_string(ADDRESS.into()));
    for change in 0..3 {
        select(&ws, &BinderRef::NoteFolder(path("A")), cx);
        focus_tree(&ws, cx);
        ws.update_in(cx, |ws, window, cx| {
            ws.on_paste_web_address(&crate::workspace::notes::PasteWebAddress, window, cx);
            match change {
                0 => ws.select_in_binder(&BinderRef::NoteFolder(path("B")), cx),
                1 => ws.binder_filter.update(cx, |input, cx| input.focus(window, cx)),
                _ => ws.project = Project::create(root.join("other"), "Other").unwrap(),
            }
        });
        cx.run_until_parked();
        assert_eq!(reads(cx), change + 1);
        assert!(cx.debug_bounds("create-web-page").is_none());
    }
}
