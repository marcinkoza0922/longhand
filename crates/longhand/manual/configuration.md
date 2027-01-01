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
| `leader` | `"space"` | The key that `leader` means in keymap files, used by the Helix and Vim keymaps (`leader f` opens the manuscript picker). | Settings › Keyboard › Leader key |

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
| `page` | `"theme"` | Writing page color. Choose `"theme"`, `"white"`, `"sepia"` or `"dark"`. | Settings › Appearance › Page appearance |
| `font` | `"Source Serif 4"` | A font family or `"system-serif"` for the system's serif. | Settings › Appearance › Prose font |
| `size` | `17` | Font size, in pixels. | Settings › Appearance › Size |
| `line_height` | `1.6` | Line height, as a multiple of the size. | Settings › Appearance › Line height |
| `measure` | Auto (key omitted) | Line length in characters. Auto aims for 70 to 140 characters per line, depending on window width. | Settings › Appearance › Line length |
| `paragraph_spacing` | `0.5` | Space between paragraphs, in lines. | Settings › Appearance › Paragraph spacing |

See [Prose typography](appearance.md#prose-typography).

<!-- m7: check against implementation -->
### [editor]
<!-- keywords: smart quotes -->

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `pane_word_count` | `true` | Show the live word count beside the title in scenes and Draft. | Settings › Editor › Word count in pane header |
| `typewriter` | `false` | Typewriter scrolling: keep the cursor's line in the middle of the editor. **Toggle typewriter scrolling** sets it. | Settings › Editor › Typewriter scrolling |
| `autocorrect` | `true` | Typographic autocorrect: curly quotes, `—` for `--`, `…` for `...` as you type. | Settings › Editor › Autocorrect |
| `caret_blink` | `"blink"` | How the text cursor blinks: `"blink"`, `"slow"` or `"steady"`. | Settings › Editor › Caret blink |

<!-- m7: check against implementation -->
### [focus]
<!-- keywords: distraction free, zen -->

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `fullscreen` | `true` | Make the window fullscreen in focus mode. | Settings › Editor › Fullscreen |
| `clean_page` | `true` | Hide marks on entering focus mode. | Settings › Editor › Hide all marks in focus mode |
| `dim` | `"paragraph"` | Keep the current `"paragraph"` or `"sentence"` bright in focus mode. Use `"none"` for all text. | Settings › Editor › Undimmed text |
| `measure` | Auto (key omitted) | Auto aims for 120 to 170 characters per line, depending on window width. A longer line length set for the current layout takes precedence. | Settings › Editor › Line length in focus mode |
| `word_count` | `true` | Show a faint corner word count in focus mode that fades while typing. | Settings › Editor › Word count in focus mode |

See [Focus mode](appearance.md#focus-mode).

### [export]
<!-- keywords: legal name, contact details, page size -->

Your details for a standard manuscript's cover, and how you like it laid out. They are yours, not the novel's, so they are here rather than in the project. The [Export dialog](export.md#the-export-dialog) shows them and saves them when you export.

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `legal_name` | empty | The name above your contact details on the manuscript cover. | Settings › Export › Legal name |
| `contact` | empty | The lines under it, such as your address, email and phone: a list, `["1 Quay Street", "Calder", "mh@example.com"]`. | Settings › Export › Contact lines |
| `page` | from your locale | A manuscript's paper: `"letter"` or `"a4"`. Without it, Letter in the United States, Canada and much of Latin America, A4 elsewhere. | Settings › Export › Page size |
| `font` | `"times"` | `"times"` uses Times New Roman in Word and OpenDocument and Tinos in PDF. `"courier"` uses Courier New and Courier Prime respectively. | Settings › Export › Font |

See [Standard manuscript](export.md#standard-manuscript-word-and-opendocument).

### [files]

Choose how to add files to Notes and Research under **Settings › Images**.

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `preferred` | `"copy"` | Show **Copy** or **Link** first. Use `"link"` for links. | Settings › Images › Preferred action |
| `ask_on_large_drops` | `true` | Confirm a copy when a dropped file exceeds the project's single-file limit. | Settings › Images › Ask before copying large drops |

### [images]
<!-- keywords: image quality -->

What to do with an image you add to `research/` (see [Adding research](files.md#adding-research)). Each question asks until you answer it with **Don't ask again**, which saves the answer here. A novel can override any of these in its own `[images]` (Manuscript settings › Images).

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `convert` | `"ask"` | The format: `"ask"`, `"keep"`, `"webp"` or `"jpeg"`. | Settings › Images › Format |
| `downscale` | `"ask"` | The resolution: `"ask"`, `"keep"`, or the most pixels on the long edge, such as `1920`. | Settings › Images › Downscaling |
| `quality` | `85` | WebP and JPEG quality, from 1 to 100. | Settings › Images › Quality |

### [startup]

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `open` | `"last-position"` | Applies to all projects. Choose `"last-position"` to resume where you left off in each project, or use `"progress"`, `"timeline"`, `"issues"`, `"corkboard"`, `"outline"` or `"none"`. | Settings › Startup › Startup view |
| `launch` | `"welcome"` | What Longhand does when started without a project to open: `"welcome"` (the welcome screen, with your recent projects) or `"last-project"` (open the project you had open last). | Settings › Startup › When Longhand starts |
| `projects_dir` | `~/Documents/Longhand Projects` | Parent folder for new projects and the starting folder for Open project. Use an absolute path. | Settings › Startup › Default project folder |

See [Startup](settings.md#startup).

### [agents]

These settings belong to this device. See [Connecting an agent](agents.md#connecting-an-agent).

| Key | Default | Meaning | In Settings |
|---|---|---|---|
| `default` | Ask | Terminal choices are `codex`, `claude`, `agy`, `hermes`, `pi`, `opencode` and `custom`. Desktop choices are `codex-desktop`, `claude-desktop`, `antigravity-ide`, `hermes-desktop`, `pi-gpui`, `opencode-desktop` and `custom-desktop`. | Settings › Agents › Default agent |
| `hide_button` | `false` | Hide the status bar button. | Settings › Agents › Hide Open agent |
| `terminal` | Automatic | Choose `xdg-terminal-exec`, `konsole`, `gnome-terminal`, `kitty`, `alacritty`, `ghostty`, `wezterm` or `xterm`. | Settings › Agents › Terminal |
| `opencode_v1` | `false` | Use the v1 MCP format. | Settings › Agents › OpenCode v1 |
| `paths` | `[]` | Override executable paths, for example `["codex=/opt/bin/codex"]`. | Settings › Agents › Program paths |
| `program` | `""` | Custom command name or absolute path. | Settings › Agents › Program |
| `arguments` | `[]` | One argument per line in Settings. For example, `["--folder", "{project}"]` passes the full folder as the second argument. Longhand uses no shell. | Settings › Agents › Arguments |
| `setup` | Instructions and skills | Use a terminal choice from above to select a matching project format for a custom program. | Settings › Agents › Project setup |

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
clean_page = true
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
`config.toml`. **Settings › Key bindings** writes it for you (see
[Changing keys](keyboard.md#changing-keys)), one section per keymap and
context, keeping your comments. Its bindings are applied after the keymap
preset, so they win; a section with `preset = "vim"` (or `"standard"`,
`"helix"`) applies only in that keymap. A binding that's wrong is reported
and skipped; the rest still apply. See
[Keymap files](keyboard.md#keymap-files) for the format.

## longhand.toml
<!-- keywords: project settings, novel settings, per project -->

Each project's settings are in `longhand.toml` at the top of its folder.
This file is what makes a folder a Longhand project. Every setting in it
has a control in [Manuscript settings](settings.md#manuscript-settings), the gear
beside the novel's title in the binder; the last column says where.

Longhand changes individual settings and keeps surrounding comments,
the order of your settings and unfamiliar keys. This also applies when
you add a dictionary word, save goals in Progress, change the stage,
change the default calendar or allow a large file. If the file has a
mistake, Project settings say so. **Restore from History** brings back
the last committed version that reads.

```toml
format = 4
id = "5d2f…"
title = "Harbour"
author = "Mara Voss"
```

| Key | Meaning | In Manuscript settings |
|---|---|---|
| `title` | The novel's title, shown in the window title and the binder. | Manuscript settings › Manuscript › Title |
| `author` | Your name. Commits use it if git has no name configured. | Manuscript settings › Manuscript › Author |
| `id` | The project's identity. Your place in the project (open item, cursor) is remembered by it. Don't change it. | |
| `format` | The file format version. Don't change it. | |

### [color_palette]

**Manage palette…** saves the ordered project colors in `longhand.toml`.
Longhand shows these alongside its built-in colors. Older versions
use `use_project` to choose between the two lists. Each `[[color_palette.colors]]` row has a stable `id`, a unique
single-line `name` and a unique six-digit `hex` value including `#`.
Keep at least one row when `use_project = true`.

### [styles]
<!-- keywords: named styles, body, character, paragraph -->

[Format › Style…](writing.md#draft-formatting) manages the styles for
every scene in a project. The table key is the permanent ID used in
scenes. You can change the display name in the picker. The special ID
`body` supplies the default for paragraphs with no other style.

```toml
[styles.letter]
name = "Letter"
paragraph = true

[styles.letter.properties]
font = "Source Serif 4"
size = "14"
color = "#244989"
first = "12"
```

### [templates]

Use Manuscript settings › Templates › Chapter and scene templates to
edit [templates](structure.md#templates). In format 7 each definition
has a stable ID. The optional `template` key on a chapter in
`manuscript/structure.toml` or in a scene’s details names that ID.

```toml
[[templates.chapters]]
id = "letter"
name = "Letter"
heading = "custom"
custom = "{pov} · {number}"
number_style = "roman"
first_scene = "emma"

[[templates.scenes]]
id = "emma"
name = "Emma"
marker = "◆ ◆ ◆"
pov = "emma"
```

On a chapter template, `number_style = "roman"` uses I, II, III and so on
through 3999 for heading numbers and new binder titles. Larger numbers
use digits. Leave it out or set it to `"decimal"` for digits throughout.

Each list in `[templates.offer]` or `[manuscript.books.open-water.templates]`
is called `chapters` or `scenes`. Put the default ID first. An omitted list
inherits the project choices, initially all definitions in file order.
An omitted marker inherits the break. An empty marker leaves blank space.

### Codex types (`codex/types/<id>.toml`)

Manuscript settings › Schemas › Codex schemas edits [Codex types](codex.md#the-type-editor)
only. Custom manuscript fields (`[[manuscript.field]]`) have been removed in
favor of built-in `location` and `author` fields on scenes and `author` on
folders.

Each type has its own `codex/types/<id>.toml` file. For the 16 built-in
top-level types, the file acts as an overlay storing your `icon`,
`show_when_empty`, `hidden_fields`, and any custom `[[field]]` definitions.
Subtypes also store `parent` and optional `shown_fields` (to re-show fields
hidden on an ancestor). If you omit `name` on a custom field, Longhand
displays a label made from the key. Fields support `min` and `max` for
numbers, `allow_custom = true` for flexible choices, `dimension` for
quantities, and `multiple = true` for choices and references. Use `to` to
limit a `ref` to a Codex type or a `section` to a manuscript level.

### Units, coordinates and travel

Use Manuscript settings › Units & Travel › Units, coordinates and travel to manage
custom measurement units and currencies (`codex/units.toml`), optional 2D,
globe and 3D coordinate frames (`codex/travel/frames.toml`), and custom travel
modes (`codex/travel/modes.toml`). See [Units and travel](codex.md#units-and-travel).

### [[manuscript.level]]
<!-- keywords: parts, acts, levels, structure -->

Existing projects can define legacy levels here. Items without an explicit
hint still use their original settings. See Manuscript settings › Schemas › Collation hints.
Use **Item settings…** in the binder
to assign an optional [hint](structure.md#levels) to an individual document or
folder, or clear **Include in draft** to set it aside. Longhand stores these in
[structure.toml](files.md#the-manuscripts-structure).

Project settings writes individual book overrides under the manuscript’s section ID. Omit any value to inherit the project default. An empty cover string leaves a book without a cover. Longhand keeps the EPUB identifier in `epub_id` when you change a manuscript ID.

```toml
[manuscript.books.open-water]
byline = "M. K. Hale"
cover = "research/open-water.jpg"

[manuscript.books.open-water.goals]
words = 75000
deadline = "2027-07-01"
daily = 700
session = 400
```

### [manuscript.style] and [manuscript.agent]

| Key | Meaning | In Manuscript settings |
|---|---|---|
| `narration` | Narration style / POV (`first-person`, `second-person`, `third-limited`, `third-omniscient`, `third-objective`, `mixed`). | Manuscript settings › Manuscript › Narration style |
| `tense` | Narrative tense (`past`, `present`, `mixed`). | Manuscript settings › Manuscript › Narrative tense |
| `world_type` | Setting category (`contemporary`, `historical`, `fantasy`, `scifi`, `other`). | Manuscript settings › Manuscript › World type |
| `setting` | Optional era, place or world premise. | Manuscript settings › Manuscript › Era and setting |
| `quotes` | Dialogue quotation style (`double` or `single`). | Manuscript settings › Manuscript › Dialogue quotes |
| `thoughts` | Internal thought convention (`italics` or `plain`). | Manuscript settings › Manuscript › Internal thoughts |
| `tone` | Optional genre, audience and tone note. | Manuscript settings › Manuscript › Genre and tone |
| `guidelines` | Enabled prebaked review guideline IDs. | Manuscript settings › Agent instructions › Review guidelines |
| `instructions` | Custom Markdown instructions written into `AGENTS.md`. | Manuscript settings › Agent instructions › Manuscript instructions |

### [language]
<!-- keywords: locale -->

Spelling and grammar settings (see
[Spelling and grammar](annotations.md#spelling-and-grammar)).

| Key | Default | Meaning | In Manuscript settings |
|---|---|---|---|
| `dialect` | `"american"` | The English spelling to check against: `"american"`, `"british"`, `"canadian"`, `"australian"` or `"indian"`. | Manuscript settings › Language › Dialect |
| `dictionary` | empty | Words accepted as spelled right. **Add word to dictionary** adds to it. The names and aliases of Codex entries are accepted without being listed. | Manuscript settings › Language › Dictionary |
| `check_tense` | `true` | Flag likely tense slips against the manuscript's narrative tense, skipping dialogue, italics and blockquotes. | Manuscript settings › Language › Check narrative tense |
| `disabled_rules` | empty | Grammar rules to turn off, by name, in addition to those off by default. | Manuscript settings › Language › Grammar rules |
| `enabled_rules` | empty | Rules to turn on: ones off by default, or rules the checker leaves off. `disabled_rules` wins over this. | Manuscript settings › Language › Grammar rules |
| `ignored` | empty | Specific issues to ignore, each with a `rule` and exact `text`. **Ignore** adds to it. | — |

```toml
[language]
dialect = "british"
dictionary = ["Calder", "harbourmaster"]
disabled_rules = ["SentenceCapitalization"]
enabled_rules = ["OxfordComma"]
```

### [timeline]

| Key | Default | Meaning | In Project settings |
|---|---|---|---|
| `calendar` | `"gregorian"` | The id of the default calendar: the one dates are shown in, and typed in when no calendar is named. | Manuscript settings › Timeline › Default calendar |

See [Calendars](story.md#calendars).

### [versioning]
<!-- keywords: backup, size limit -->

| Key | Default | Meaning | In Project settings |
|---|---|---|---|
| `max_file_mb` | `10` | Files larger than this, in MB, are held back from commits. | Manuscript settings › Version control › Largest file |
| `max_binaries_mb` | `200` | Binary files beyond this total, in MB, are held back from commits. | Manuscript settings › Version control › All binary files |
| `allow_large` | empty | Files to commit even when they exceed a size limit. Paths are relative to the project folder. **Commit anyway** adds files to this list. | Manuscript settings › Version control › File size exceptions |
| `auto_push` | `false` | Push to the remote after each commit Longhand makes. | Manuscript settings › Version control › Push after each commit |

The remote itself isn't here: it is the repository's `origin`, in its git config (Manuscript settings › Version control › Remote sets it). See [Large files](files.md#large-files) and [Remotes and pushing](files.md#remotes-and-pushing).

<!-- m7: check against implementation -->
### [goals]
<!-- keywords: word count goal -->

| Key | Default | Meaning | In Project settings |
|---|---|---|---|
| `words` | none | Target word count for the manuscript. | Manuscript settings › Goals › Manuscript target |
| `deadline` | none | The date you want to finish, as `"2027-06-30"`. | Manuscript settings › Goals › Deadline |
| `daily` | none | Words per day. | Manuscript settings › Goals › Daily goal |
| `session` | none | Default word goal for each new writing session. | Manuscript settings › Goals › Session goal |

See [Goals and progress](goals.md#project-goals).

<!-- m7: check against implementation -->
### Manuscript stage

**Manuscript settings › Manuscript › Stage**

Use `stage` under `[manuscript]` or `[manuscript.books.<id>]`.
Choose `plan`, `draft`, `revision`, `editing`, `proofreading` or `complete`.
Omit the book key to inherit the project setting. Omit the project key
for Draft. See [Stage](goals.md#stage).

### Binder numbering

**Manuscript settings › Manuscript › Numbering scope**

Set `numbering_scope` under `[manuscript]` or `[manuscript.books.<id>]`.
Choose `whole_manuscript` (the project default) or `direct_parent`.
Omit the book key to inherit the project setting.

### The project's [export]
<!-- keywords: title page, author name, pen name -->

How the novel is exported (see [Import and export](export.md#export-settings)).

| Key | Default | Meaning | In Project settings |
|---|---|---|---|
| `byline` | the `author` | The name on the cover of a manuscript or e-book. | Manuscript settings › Export › Byline |
| `scene_break` | `"* * *"` | Default break inherited by templates. A standard manuscript always uses `#`. | Manuscript settings › Export › Scene break |
| `include` | all scenes | Export scenes at or above `"idea"`, `"outline"`, `"draft"`, `"revised"` or `"final"`. You can change the minimum for each export. | Manuscript settings › Export › Minimum scene status |
| `cover` | none | The EPUB's cover picture, a path in the project such as `"research/cover.jpg"`. | Manuscript settings › Export › Cover |

```toml
[export]
byline = "M. K. Hale"
include = "revised"
cover = "research/cover.jpg"
```

### The project's [images]

The novel's own answers to the image questions, each overriding yours
([`[images]`](#images)) when set; left out, yours apply.

| Key | Default | Meaning | In Project settings |
|---|---|---|---|
| `convert` | yours | `"ask"`, `"keep"`, `"webp"` or `"jpeg"`. | Manuscript settings › Images › Format |
| `downscale` | yours | `"ask"`, `"keep"`, or the most pixels on the long edge. | Manuscript settings › Images › Downscaling |
| `quality` | yours | WebP and JPEG quality, from 1 to 100. | Manuscript settings › Images › Quality |

## Outside the project
<!-- keywords: cache, data folder -->

Longhand remembers your place in each project (the open item, the cursor,
which panels are shown, the story views' settings, recent items and
commands) in `~/.local/state/longhand/<project id>/ui.toml` (or under
`$XDG_STATE_HOME`). It's safe to delete; you only lose your place.
