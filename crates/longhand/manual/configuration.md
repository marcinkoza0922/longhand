# Configuration reference

Longhand has two kinds of settings: yours, which apply to every project, in
`config.toml` and `keymap.toml`; and the project's, which travel with the
novel, in its `longhand.toml`. All are plain TOML files you can edit in any
text editor. Every setting is optional; a missing one has the default given
here.

## config.toml

Your settings live in `~/.config/longhand/config.toml` (or
`$XDG_CONFIG_HOME/longhand/config.toml` if you set `XDG_CONFIG_HOME`).
Longhand creates it when it first saves a setting for you, such as the
keymap you chose. When it does, it keeps the rest of the file as you wrote
it, comments included.

If the file has a mistake (an unknown key, a misspelled value), Longhand
says so in the terminal it was started from and uses the defaults for
everything, so a typo never stops you from opening your novel.

Longhand reads the file when it starts. **Reload keymaps** in the command
palette reads it again, with your key bindings.

### [keymap]

| Key | Default | Meaning |
|---|---|---|
| `preset` | `"standard"` | The keymap: `"standard"`, `"helix"` or `"vim"`. Also set by **Use the Standard keymap**, **Use the Helix keymap** and **Use the Vim keymap** in the command palette. |
| `leader` | `"space"` | The key that `leader` means in keymap files, used by the Helix and Vim keymaps (`leader f` opens the scene picker). |

See [Keyboard](keyboard.md#presets).

<!-- m7: check against implementation -->
### [theme]

| Key | Default | Meaning |
|---|---|---|
| `name` | none | One theme, always. The theme picker sets it. |
| `light` | `"Longhand Light"` | With no `name`: the theme while the system is light. |
| `dark` | `"Longhand Dark"` | With no `name`: the theme while the system is dark. |

See [Themes](appearance.md#themes).

<!-- m7: check against implementation -->
### [prose]

| Key | Default | Meaning |
|---|---|---|
| `font` | your system's serif | The prose font family, such as `"Literata"`. |
| `size` | `17` | Font size, in pixels. |
| `line_height` | `1.6` | Line height, as a multiple of the size. |
| `measure` | `70` | Line length, in characters of the prose font. |
| `paragraph_spacing` | `0.5` | Space between paragraphs in live preview and rendered, in lines. |

See [Prose typography](appearance.md#prose-typography).

<!-- m7: check against implementation -->
### [editor]

| Key | Default | Meaning |
|---|---|---|
| `typewriter` | `false` | Typewriter scrolling: keep the cursor's line in the middle of the editor. **Toggle typewriter scrolling** sets it. |
| `autocorrect` | `true` | Typographic autocorrect: curly quotes, `—` for `--`, `…` for `...` as you type. |

<!-- m7: check against implementation -->
### [focus]

| Key | Default | Meaning |
|---|---|---|
| `fullscreen` | `true` | Make the window fullscreen in focus mode. |
| `dim` | `"paragraph"` | What stays undimmed in focus mode: `"paragraph"`, `"sentence"` (the cursor's sentence), or `"none"` (nothing is dimmed). |

See [Focus mode](appearance.md#focus-mode).

### A complete example

```toml
[keymap]
preset = "helix"
leader = "space"

[theme]
light = "Longhand Light"
dark = "Longhand Dark"

[prose]
font = "Literata"
size = 18
line_height = 1.6
measure = 66
paragraph_spacing = 0.5

[editor]
typewriter = false
autocorrect = true

[focus]
fullscreen = true
dim = "sentence"
```

## keymap.toml

Your own key bindings go in `~/.config/longhand/keymap.toml`, next to
`config.toml`. They are applied after the keymap preset, so they win. A
binding that's wrong is reported and skipped; the rest still apply. See
[Keymap files](keyboard.md#keymap-files) for the format.

## longhand.toml

Each project's settings are in `longhand.toml` at the top of its folder.
This file is what makes a folder a Longhand project. Longhand rewrites it
when it changes a setting (adding a word to the dictionary, say), so
comments in it aren't kept; settings it doesn't know are.

```toml
format = 1
id = "5d2f…"
title = "Harbour"
author = "Mara Voss"
```

| Key | Meaning |
|---|---|
| `title` | The novel's title, shown in the window title and the binder. |
| `author` | Your name. Commits use it if git has no name configured. |
| `id` | The project's identity. Your place in the project (open item, cursor) is remembered by it. Don't change it. |
| `format` | The file format version. Don't change it. |

### [language]

Spelling and grammar settings (see
[Spelling and grammar](annotations.md#spelling-and-grammar)).

| Key | Default | Meaning |
|---|---|---|
| `dialect` | `"american"` | The English spelling to check against: `"american"`, `"british"`, `"canadian"`, `"australian"` or `"indian"`. |
| `dictionary` | empty | Words accepted as spelled right. **Add word to dictionary** adds to it. Entity names and aliases are accepted without being listed. |
| `disabled_rules` | empty | Grammar rules to turn off, by name, in addition to those off by default. |
| `enabled_rules` | empty | Rules to turn on: ones off by default, or rules the checker leaves off. `disabled_rules` wins over this. |

```toml
[language]
dialect = "british"
dictionary = ["Calder", "harbourmaster"]
disabled_rules = ["SentenceCapitalization"]
enabled_rules = ["OxfordComma"]
```

### [timeline]

| Key | Default | Meaning |
|---|---|---|
| `calendar` | `"gregorian"` | The id of the default calendar: the one dates are shown in, and typed in when no calendar is named. |

See [Calendars](story.md#calendars).

### [versioning]

| Key | Default | Meaning |
|---|---|---|
| `max_file_mb` | `10` | Files larger than this, in MB, are held back from commits. |
| `max_binaries_mb` | `200` | Binary files beyond this total, in MB, are held back from commits. |
| `allow_large` | empty | Paths, relative to the project folder, committed even though they exceed a limit. |

See [Large files](files.md#large-files).

<!-- m7: check against implementation -->
### [goals]

| Key | Default | Meaning |
|---|---|---|
| `words` | none | The manuscript's word target. |
| `deadline` | none | The date you want to finish, as `"2027-06-30"`. |
| `daily` | none | Words a day. |
| `session` | none | The goal each new writing session starts with. |

See [Goals and progress](goals.md#project-goals).

<!-- m7: check against implementation -->
### [revision]

Revision passes, one `[[revision.passes]]` table each:

| Key | Meaning |
|---|---|
| `id` | The pass's id, lowercase with hyphens. |
| `name` | The name shown, such as `"Pass 2 – dialogue"`. |
| `color` | One of `"thread-1"` … `"thread-8"`. |

```toml
[[revision.passes]]
id = "dialogue"
name = "Pass 2 – dialogue"
color = "thread-3"
```

See [Revision passes](revision.md#revision-passes).

## Outside the project

Longhand remembers your place in each project (the open item, the cursor,
which panels are shown, the story views' settings, recent items and
commands) in `~/.local/state/longhand/<project id>/ui.toml` (or under
`$XDG_STATE_HOME`). It's safe to delete; you only lose your place.
