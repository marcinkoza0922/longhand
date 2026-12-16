# The first page (milestone 25, done)

The [novelist’s review](novelist-review.md#can-i-just-start-writing) asks
how to get the first words down, plan a novel or bring in a draft. The
[welcome screen](../ui/README.md#the-welcome-screen) offers all three.

- **Start writing** opens a blank scene with the keyboard in the prose.
  The inspector starts collapsed. Its [rail](../ui/page-and-panels.md#collapsible-sidebars)
  stays visible, and the usual per-project UI state remembers the choice.
- **Plan on cards** makes the same chapter and scene, with the keyboard
  in the first card’s [synopsis](../ui/views/manuscript.md#the-corkboard).
  Both choices apply only at creation. Subsequent visits follow Startup.
- **Import a manuscript** opens the [split preview](../import-export/import.md)
  before creating anything. The selected rules and warnings stay in place
  through Help, a cancelled folder picker or a refusal to use a nonempty
  folder. An import into an existing project still appends chapters.

The [title](../editor/README.md#scene-heading) can wait. An unnamed scene
shows up by its opening words in the binder, its filter, the scene pickers,
the corkboard and the outline. Opening words never become metadata. The
project format stays at 4.

The window tests in `app/welcome/tests.rs` follow all three starts into
the saved files. `workspace/tests/page.rs` follows three unnamed scenes
through typing, renaming, clearing a title and finding the scene again.
For a look at the preview, run
`cargo xtask shot --import sample-odt welcome`.
