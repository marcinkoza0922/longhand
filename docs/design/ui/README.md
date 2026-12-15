# UI

- [Views](views/README.md): corkboard, outline and the story views; the binder, inspector and Review for story records; findings.
- [Keymaps](keymaps.md): the Standard, Helix and Vim presets, prose motions, pickers, the command palette, and the key binding editor (milestone 12, done).
- [Themes](themes.md): the theme format, bundled collections, licenses, the semantic palette, prose typography.
- [Help](help.md): the in-app manual, F1, tooltips, keywords for search.
- [Menus](menus.md): the menu bar, Open Recent, Close Project, the editor's context menu, the clickable status bar.
- [Settings](settings.md): the writer's settings page (`config.toml`), with fuzzy search over names and keywords.
- [Novel settings](novel-settings.md): the novel's settings (`longhand.toml`), a dialog opened from the gear beside its title.
- [Page and panels](page-and-panels.md): the writing area as a sheet on a desk, its theme colors, and collapsible sidebars with rails (milestone 13).

## Layout

An IDE-style dock layout (using GPUI Kit docks). Every panel can be toggled
from the keyboard. Milestone 13 makes the writing area a sheet on a desk
and gives the panels collapse buttons and rails ([Page and
panels](page-and-panels.md)).

- **Left: Binder.** The structure tree (parts, chapters, scenes), the bible
  grouped by type, notes and research. Filter-as-you-type.
- **Center: Editor tabs and splits.** Scenes, entity sheets, and the
  timeline, knowledge and thread views.
- **Right: Inspector.** Context for the current item: scene metadata, entities
  mentioned in it, annotations, threads. For a scene (milestone 3): an
  editable form for title, status, POV, synopsis and word goal; the
  entities mentioned, grouped by type, with counts; ambiguous names. For an
  entity: the scenes that mention it, in reading order, and what refers to
  it. Toggled with `Ctrl+Alt+I`, focused with `Ctrl+3`.
- **Bottom: Review, Diagnostics, History and Search.** Proposals,
  suggestions, Harper diagnostics, agent activity, git history and Find in
  Project.
  In milestone 5 the bottom panel has two tabs. **Review** lists open
  proposals (author, record, note; the diff below the selected one; Accept,
  Reject), then open suggestions and comments not written by the writer,
  across all scenes in reading order (activating one opens the scene at it,
  where Apply and Reject work as in the editor, with undo). **Diagnostics**
  lists the open scene's diagnostics; activating one moves the cursor
  there. The status bar counts open proposals. Milestone 9 adds a third
  tab, **History** ([Version control in the app](../version-control/milestone-9.md#history)),
  and milestone 11 a fourth, **Search** ([Find and replace](../editor/find-replace.md)).
  - The panel sits under the editor (between binder and inspector),
    resizable, hidden at first; whether it's shown and its tab are kept
    in UI state. A proposal row shows the record, its type, the author
    and note, and "changed since" or "record gone"; the selected one's
    details and diff are beside the list, with Accept and Reject. Notes
    include Harper's suggestions. Activating a proposal opens its record
    and keeps the keyboard in the panel.
  - Accepting saves the record first if it's open with unsaved edits (and
    refuses, saying why, if it can't be saved), then asks if the record
    differs from the proposal's base. The open sheet or type is reloaded.
  - The diff (`longhand_core::diff`): fields in the new file's order (the
    removed ones last), values written on one line (lists as `a, b`),
    compared as values, so reformatting isn't a change; `provenance` is
    left out, since accepting keeps it. Lines with two of context, the
    rest counted ("7 unchanged lines"); words inside a changed line are
    marked when the old and new line share at least 30% of their words.
    Removed and added text have red and green backgrounds and `−`/`+`/`~`
    markers; changed words are underlined too.
  - Keys: `Ctrl+Alt+J` toggles the panel, `Ctrl+4` focuses it,
    `Ctrl+Shift+R` opens Review and `Ctrl+Shift+D` Diagnostics (`leader r`
    and `leader d` in Helix and Vim), `F7`/`Shift+F7` (`]r`/`[r`) go to the
    next and previous item to review (a note opens in its scene; a
    proposal is selected in the panel). In the panel: Up/Down (`j`/`k`),
    Enter, Left/Right (`h`/`l`) switch tabs, Escape back to the editor;
    Accept and Reject are `Ctrl+Alt+A`/`Ctrl+Alt+X` (as Apply and Reject
    for a suggestion), `a`/`x` in Helix and Vim.

## Startup

By default, opening a project restores the last scene you edited, with the
cursor and scroll position where you left them (from `~/.local/state`). This
is configurable:

```toml
# ~/.config/longhand/config.toml
[startup]
open = "last-position"   # last-position | progress | timeline | none
launch = "welcome"       # welcome | last-project
```

It can also be overridden per project in `longhand.toml` (`[startup] open`).
Built in milestone 11, with its control in [Settings](settings.md#the-pages).
The corkboard and the outline aren't built yet; they join the choices when
they are. `launch` is what Longhand does when started without a project:
the welcome screen (with the recent projects) or the project open last.
