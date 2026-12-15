# Configuration reference
<!-- keywords: preferences, options, configure, customize -->

Longhand has two kinds of settings: yours, which apply to every project, in
`config.toml` and `keymap.toml`; and the project's, which travel with the
novel, in its `longhand.toml`. All are plain TOML files you can edit in any
text editor. Every setting is optional; a missing one has the default given
here.

## config.toml
<!-- keywords: preferences, settings file, options -->

Your settings live in `~/.config/longhand/config.toml` (or
`$XDG_CONFIG_HOME/longhand/config.toml` if you set `XDG_CONFIG_HOME`).
Longhand creates it when it first saves a setting for you, such as the
keymap you chose. When it does, it keeps the rest of the file as you wrote
it, comments included.

Every setting here has a control in [Settings](settings.md), which is
where you'd usually change it; the last column says where. You can still
edit the file by hand: Longhand notices when it changes and follows it.

If the file has a mistake (an unknown key, a misspelled value), Longhand
says so at the top of Settings (and in the terminal it was started from)
and uses what it had before (the defaults, when it starts), so a typo never
stops you from opening your novel. Settings can't be changed until the
file is fixed; **Start over** there sets it aside as `config.toml.broken`.
The status bar counts "config problems" too: click it for the list, with
the line that's wrong.

**Reload keymaps** in the command palette reads it again, with your key
bindings.

### [keymap]
<!-- keywords: keyboard preset -->

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `preset` | `"standard"` | The keymap: `"standard"`, `"helix"` or `"vim"`. Also set by **Use the Standard keymap**, **Use the Helix keymap** and **Use the Vim keymap** in the command palette. | Settings › Keyboard › Keymap |
| `leader` | `"space"` | The key that `leader` means in keymap files, used by the Helix and Vim keymaps (`leader f` opens the scene picker). | Settings › Keyboard › Leader key |

See [Keyboard](keyboard.md#presets).

<!-- m7: check against implementation -->
### [theme]
<!-- keywords: colors, dark mode -->

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `name` | none | One theme, always. The theme picker sets it. | Settings › Appearance › Theme |
| `light` | `"Longhand Light"` | With no `name`: the theme while the system is light. | Settings › Appearance › Light theme |
| `dark` | `"Longhand Dark"` | With no `name`: the theme while the system is dark. | Settings › Appearance › Dark theme |

See [Themes](appearance.md#themes).

<!-- m7: check against implementation -->
### [prose]
<!-- keywords: typeface, line spacing, paragraph spacing, text width -->

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `font` | your system's serif | The prose font family, such as `"Literata"`. | Settings › Appearance › Prose font |
| `size` | `17` | Font size, in pixels. | Settings › Appearance › Size |
| `line_height` | `1.6` | Line height, as a multiple of the size. | Settings › Appearance › Line height |
| `measure` | `70` | Line length, in characters of the prose font. | Settings › Appearance › Line length |
| `paragraph_spacing` | `0.5` | Space between paragraphs in live preview and rendered, in lines. | Settings › Appearance › Paragraph spacing |

See [Prose typography](appearance.md#prose-typography).

<!-- m7: check against implementation -->
### [editor]
<!-- keywords: smart quotes -->

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `typewriter` | `false` | Typewriter scrolling: keep the cursor's line in the middle of the editor. **Toggle typewriter scrolling** sets it. | Settings › Editor › Typewriter scrolling |
| `autocorrect` | `true` | Typographic autocorrect: curly quotes, `—` for `--`, `…` for `...` as you type. | Settings › Editor › Autocorrect |

<!-- m7: check against implementation -->
### [focus]
<!-- keywords: distraction free, zen -->

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `fullscreen` | `true` | Make the window fullscreen in focus mode. | Settings › Editor › Fullscreen |
| `dim` | `"paragraph"` | What stays undimmed in focus mode: `"paragraph"`, `"sentence"` (the cursor's sentence), or `"none"` (nothing is dimmed). | Settings › Editor › What stays bright |

See [Focus mode](appearance.md#focus-mode).

### [export]
<!-- keywords: legal name, contact details, page size -->

Your details for a standard manuscript's cover, and how you like it laid out. They are yours, not the novel's, so they are here rather than in the project. The [Export dialog](export.md#the-export-dialog) shows them and saves them when you export.

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `legal_name` | empty | The name you write under, top left of a manuscript's cover. | Settings › Export › Legal name |
| `contact` | empty | The lines under it, such as your address, email and phone: a list, `["1 Quay Street", "Calder", "mh@example.com"]`. | Settings › Export › Contact lines |
| `page` | from your locale | A manuscript's paper: `"letter"` or `"a4"`. Without it, Letter in the United States, Canada and much of Latin America, A4 elsewhere. | Settings › Export › Page size |
| `font` | `"times"` | A manuscript's font: `"times"` (Times New Roman) or `"courier"` (Courier New, or Courier Prime in a PDF). | Settings › Export › Font |

See [Standard manuscript](export.md#standard-manuscript-word-and-opendocument).

### [images]
<!-- keywords: image quality -->

What to do with an image you add to `research/` (see [Adding research](files.md#adding-research)). Each question asks until you answer it with **Don't ask again**, which saves the answer here. A project's `longhand.toml` can override any of these in its own `[images]`.

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `convert` | `"ask"` | The format: `"ask"`, `"keep"`, `"webp"` or `"jpeg"`. | Settings › Images › Format |
| `downscale` | `"ask"` | The resolution: `"ask"`, `"keep"`, or the most pixels on the long edge, such as `1920`. | Settings › Images › Downscaling |
| `quality` | `85` | WebP and JPEG quality, from 1 to 100. | Settings › Images › Quality |

### [startup]

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `open` | `"last-position"` | What opens with a project: `"last-position"` (the item open last, with the cursor where it was), `"progress"`, `"timeline"` or `"none"`. A project's `longhand.toml` can choose its own. | Settings › Startup › What opens with a project |
| `launch` | `"welcome"` | What Longhand does when started without a project to open: `"welcome"` (the welcome screen, with your recent projects) or `"last-project"` (open the project you had open last). | Settings › Startup › When Longhand starts |

See [Startup](settings.md#startup).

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

[export]
legal_name = "Margaret K. Hale"
contact = ["1 Quay Street", "Calder CA1 2BT", "mkhale@example.com"]
page = "a4"
font = "times"

[images]
convert = "webp"
downscale = 1920
quality = 85

[startup]
open = "last-position"
launch = "welcome"
```

## keymap.toml
<!-- keywords: custom shortcuts, rebind keys -->

Your own key bindings go in `~/.config/longhand/keymap.toml`, next to
`config.toml`. They are applied after the keymap preset, so they win. A
binding that's wrong is reported and skipped; the rest still apply. See
[Keymap files](keyboard.md#keymap-files) for the format.

## longhand.toml
<!-- keywords: project settings, novel settings, per project -->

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
<!-- keywords: locale -->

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
<!-- keywords: backup, size limit -->

| Key | Default | Meaning |
|---|---|---|
| `max_file_mb` | `10` | Files larger than this, in MB, are held back from commits. |
| `max_binaries_mb` | `200` | Binary files beyond this total, in MB, are held back from commits. |
| `allow_large` | empty | Paths, relative to the project folder, committed even though they exceed a limit. **Commit anyway** in Large files adds to it. |
| `auto_push` | `false` | Push to the remote after each commit Longhand makes. **Version control settings…** sets it, with the limits. |

The remote itself isn't here: it is the repository's `origin`, in its git config. See [Large files](files.md#large-files) and [Remotes and pushing](files.md#remotes-and-pushing).

<!-- m7: check against implementation -->
### [goals]
<!-- keywords: word count goal -->

| Key | Default | Meaning |
|---|---|---|
| `words` | none | The manuscript's word target. |
| `deadline` | none | The date you want to finish, as `"2027-06-30"`. |
| `daily` | none | Words a day. |
| `session` | none | The goal each new writing session starts with. |

See [Goals and progress](goals.md#project-goals).

<!-- m7: check against implementation -->
### [revision]
<!-- keywords: track changes -->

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

### The project's [export]
<!-- keywords: title page, author name, pen name -->

How the novel is exported (see [Import and export](export.md#export-settings)).

| Key | Default | Meaning |
|---|---|---|
| `byline` | the `author` | The name on the cover of a manuscript or e-book. |
| `scene_break` | `"* * *"` | What separates scenes in an EPUB, a book PDF and Markdown. A standard manuscript always uses `#`. |
| `include` | all scenes | The lowest status exported: `"idea"`, `"outline"`, `"draft"`, `"revised"` or `"final"`. The Export dialog starts with it and can change it for one export. |
| `cover` | none | The EPUB's cover picture, a path in the project such as `"research/cover.jpg"`. |

```toml
[export]
byline = "M. K. Hale"
include = "revised"
cover = "research/cover.jpg"
```

## Outside the project
<!-- keywords: cache, data folder -->

Longhand remembers your place in each project (the open item, the cursor,
which panels are shown, the story views' settings, recent items and
commands) in `~/.local/state/longhand/<project id>/ui.toml` (or under
`$XDG_STATE_HOME`). It's safe to delete; you only lose your place.
