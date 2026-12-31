# gpui-component (vendored)

- Upstream: [gpui-kit](https://github.com/longbridge/gpui-kit), crate
  `crates/component`, published as `gpui-component` **1.1.0** (updated from
  0.13.0 by 3-way merge preserving Longhand's changes).
- Copied unmodified from crates.io; the workspace uses it through
  `[patch.crates-io]` in the root `Cargo.toml`.
- License: Apache-2.0 (`LICENSE-APACHE`).

## Why

Milestone 11's menu bar (`docs/design/ui/menus.md`). `AppMenuBar` and
`PopupMenu` show each item's key as GPUI's highest-precedence binding for
its action, which disagrees with Longhand's keys (`crates/longhand/src/keys.rs`)
for chords (`Ctrl+Alt+V T`), modal sequences (`Space v t`) and bindings a
deeper context hides. The menu bar also had no way to open from the
keyboard (F10, Alt and a letter), didn't grey out items that can't run, and
had no mnemonics.

## Changes

Each is marked with a `// longhand:` comment.

`Input` and `Editor` accept an optional `caret_color` alongside
`selection_color` for writing pages with their own background.

Codex field labels use the public `tooltip::ManagedTooltipExt` in
`src/tooltip.rs` so opening a context menu dismisses the field help.

1. **A hook for the keys beside menu items.** `menu::set_key_labels(cx, f)`
   sets a global function from an action to the label shown beside it (or
   none). When it is set, `PopupMenu::render_key_binding` uses it instead of
   looking up a binding, in every popup menu (the menu bar, context menus,
   dropdowns). File: `src/menu/popup_menu.rs` (`MenuKeyLabels`,
   `set_key_labels`), exported from `src/menu/mod.rs`.
2. **Greying out what can't run.** When a menu-bar menu's popup is built,
   `PopupMenu::disable_unavailable` disables each action item (in submenus
   too) that no handler on the dispatch path of the focus the menu took over
   would take (`Window::is_action_available_in`), as native menus validate
   their items. Files: `src/menu/popup_menu.rs`, `src/menu/app_menu_bar.rs`
   (`AppMenu::build_popup_menu`).
   On dismissal the popup restores focus once. The bar no longer takes
   focus back after a command has moved it away from a hidden panel.
   Debug selectors on menu names and item labels let window tests click
   them regardless of the font.
3. **Opening from the keyboard.** `AppMenuBar::open(ix)`, `close()` and
   `is_open()`. A menu opened by `open`, or reached with Left and Right,
   starts with its first enabled item selected (`select_first`,
   `PopupMenu::select_first_item`). File: `src/menu/app_menu_bar.rs`.
4. **Mnemonics.** A `&` in a menu's name marks the letter after it, drawn
   underlined in the menu bar (`&&` is a literal `&`); the popup's
   accessibility label is the name without it (`split_mnemonic`). As on
   Windows, the underline shows only while the application says Alt is
   held (`AppMenuBar::set_alt_held`) or while a menu opened with `open` is
   open (`shows_mnemonics`). File: `src/menu/app_menu_bar.rs`.
5. **Select: previews and opening from code.** While a `SelectState`'s
   menu is open, it emits `SelectHighlight(value)` when the keyboard
   cursor moves to an item, so an application can preview it (Longhand's
   theme and font settings); the list adapter calls a new `on_highlight`
   hook from `set_selected_index`, and the select emits deferred, only
   while still open. `SelectState::open` opens the menu with the keyboard
   in it (in its search field, even before the select was ever drawn), and
   `is_open` says whether it is. Files: `src/select.rs`,
   `src/searchable_list/adapter.rs`.
6. **For an application's tests** (`#[doc(hidden)]`):
   `AppMenuBar::open_popup`, `PopupMenu::item_states` (label, enabled,
   checked) and `PopupMenu::submenu_named`. Files: `src/menu/app_menu_bar.rs`,
   `src/menu/popup_menu.rs`.

7. **Menus as tall as they need to be.** A popup menu was scrollable only
   when it had more than 20 items, and then at most half the window's height
   and 450 px, with nothing showing that it went on. Now every menu may
   scroll and is at most the window's height less a margin; a menu of the
   menu bar stays below the bar (`set_max_height`). One that is cut off
   fades at that edge, with a chevron (`update_cut_off`,
   `render_cut_edge`), and the item the keyboard selects is scrolled clear
   of the fade (`reveal_item`, in place of `ScrollHandle::scroll_to_item`).
   For an application's tests: `is_cut_off` and `selected_is_clear`. Files:
   `src/menu/popup_menu.rs`, `src/menu/app_menu_bar.rs`.
8. **Immediate focus restore when a dialog has no exit transition.**
   `WindowState::defer_close_dialog` waited `ANIMATION_DURATION` before
   restoring focus even when `exit_enabled` was `false` (reduced motion or zero
   duration) and the dialog was already unmounted, leaving focus blank on a
   stacked parent dialog. It now delegates to `close_dialog`, which also falls
   back to `modal_focus_container()` when the previous focus handle is missing
   or unrendered. File: `src/root.rs`.
9. **Snappy in-place fade for dialogs.** `DialogEntrance`'s default is now
   `Fade` instead of `SlideDown`, with asymmetric enter/exit timing (110 ms in,
   75 ms out, clamped by `motion.duration_normal` so zero-duration themes still
   disable motion) and cubic shadow-alpha ramping so drop shadows do not bleed
   through a translucent surface mid-fade. `ActiveDialog` tracks the resolved
   `exit_duration` so `WindowState::defer_close_dialog` waits only that exit
   duration before restoring focus rather than `ANIMATION_DURATION` (250 ms).
   Files: `src/dialog/entrance.rs`, `src/dialog/dialog.rs`, `src/root.rs`.
10. **Relative 1.4 line heights so descenders are not clipped.**
    `Input`, `Label`, and `InputGroup` set an absolute `rems(1.25)` line height
    that stayed 20 px even when a caller styled an input or label with a larger
    font (`.text_2xl()`, `.text_size(px(26.))`), clipping descenders (`g`, `y`,
    `p`, `q`) against `overflow_x_hidden`. `Checkbox`, `Radio`, `Button`,
    `Toggle`, `Tab`, and `Attachment` used `relative(1.25)` (and `16`/`18` px
    inner heights on compact tabs), which is shorter than `ascent + descent` in
    Noto Sans (`1.362`) and Source Serif 4 (`1.371`). All now use
    `relative(1.4)`; single-line `Input` switches to `h_auto()` when a custom
    `font_size` is styled on it; and `XSmall`/`Small` `Segmented`/`Folder` tabs
    bump their inner height to `18`/`20` px. Files: `src/input/input.rs`,
    `src/input/group.rs`, `src/label.rs`, `src/checkbox.rs`, `src/radio.rs`,
    `src/button/button.rs`, `src/button/toggle.rs`, `src/tab/tab.rs`,
    `src/attachment.rs`.
11. **Content-sized dialog footer buttons.** `DialogClose::render` and
    `DialogAction::render` wrapped their child button in `div().size_full()`,
    which stretched footer buttons across the full width of the dialog and
    defeated `DialogFooter`'s `.justify_flex_end()`. Both now wrap with
    `div().flex_none()`. File: `src/dialog/footer.rs`.
12. **Live highlight after synchronous search.** `ListState::search` checked
    the previous frame's `rows_cache` to decide whether to highlight the first
    row after `perform_search`, leaving nothing selected when a synchronous
    delegate went from empty (or unrendered) to non-empty. It now checks the
    delegate's live section/item counts. File: `src/list/list.rs`.
13. **Keep selection highlight while a menu-bar menu is open.** `AppMenuBar`
    captures `WindowState::focused_input` when opening a menu, passes the open
    `PopupMenu`'s focus handle to `AnyInputState::set_selection_focus`, and
    clears it when closing or reloading, matching `context_menu.rs`. File:
    `src/menu/app_menu_bar.rs`.
14. **Open and inspect `ComboboxState` from code.** Added `is_open` and `open`
    methods mirroring `SelectState`, so settings keyboard navigation can open
    and query the font combobox. File: `src/combobox.rs`.
15. **Keep `Enter` confirming dialogs.** Upstream 1.1.0 added
    `KeyBinding::new("enter", gpui::NoAction, Some(CONTENT_CONTEXT))` so
    controls inside a dialog swallow `Enter` and rely on
    `confirm_unclaimed_enter`, which skips confirming when a focused control
    calls `prevent_default()`. Removed that `NoAction` binding so `Enter`
    keeps confirming dialogs as in 0.13.0. File: `src/dialog/mod.rs`.
16. **Do not emit `Confirm` when dismissing a single-select `Combobox`.**
    Closing a single-select combobox via Escape (`on_cancel`), clicking outside
    (`dismiss`), or toggling the trigger closed (`toggle_menu`) emitted
    `ComboboxEvent::Confirm` with the existing selection, causing the editor's
    font picker to insert empty `.run` font markers when opened and dismissed.
    Now only multi-select comboboxes emit `Confirm` on those close paths.
    File: `src/combobox.rs`.

The crate's own tests were not run here (its dev-dependencies build a second
GPUI); the test-only `AppMenuBar` literal was given the new field so it
still compiles. Longhand's tests (`crates/longhand/src/app/menu_bar/tests.rs`)
cover the changes.

- **Selection color.** `Editor` and `Input` accept a per-view selection
  tint so the highlighter can preview the pen color during a drag.

## Upstream

Not yet proposed. The key-label hook, greying out unavailable items in the
menu bar, menus that fit the window, `AppMenuBar::open` and the select's highlight event and `open`
would each make a small, additive pull request; mnemonics would want a
decision on the `&` convention (it is Windows'), including showing the
underline only while Alt is held.
