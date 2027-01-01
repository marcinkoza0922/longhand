# Fuzzing

Longhand reads files it didn't write (imports, themes, hand-edited project
files, an agent's messages) and hands byte ranges of the writer's prose to the
editor. Fuzzing looks for the input that makes it panic, hang, or quietly
change what the writer wrote.

```sh
cargo xtask fuzz --list                 # the targets
cargo xtask fuzz                        # all of them, a minute each
cargo xtask fuzz prose mcp --seconds 600
cargo xtask fuzz import_odt views --jobs 2 --max-len 8192
cargo xtask fuzz files --seconds 0      # look again at the failures found before
```

It needs `rustup toolchain install nightly` and `cargo install cargo-fuzz`.
The first build takes several minutes: every dependency is built again with
AddressSanitizer.

## Parts

- `crates/longhand-fuzz`: the targets, ordinary functions from bytes to
  nothing that panic when a promise is broken. `TARGETS` in `src/lib.rs` lists
  them; each module in `src/targets/` says how it reads its input. Seeds and
  dictionary words are in `src/seeds.rs` and `src/seeds/words.rs`.
- `fuzz/`: a libFuzzer binary per target, as `cargo fuzz` wants them. It is a
  workspace of its own, since it needs nightly. Each binary calls one target
  directly so the others' coverage counters can be left out.
- `cargo xtask fuzz` (`crates/xtask/src/fuzz.rs`): builds, runs several
  targets at once, carries on after a crash, then groups the failures by where
  they panic and shrinks one input of each. Naming a target twice runs it once.
  By default each target gets 60 seconds and a 2,048-byte input limit.

`fuzz/corpus/` (inputs worth keeping between runs) and `fuzz/artifacts/`
(inputs that failed) are ignored by git.

## What targets check

Not panicking is the least of it. A target checks what the code's own docs
promise: ranges can be sliced out of the text, a file that parses survives
being saved, placed annotations survive a round trip, an
exported package is well-formed, an agent can't write outside the project. When
a check fails, decide which is wrong, the code or the promise, and fix that.

- `import_odt` and `import_docx` accept whole ZIP files starting with `PK`.
  To mutate XML directly, separate the parts with a line containing `=====`.
  ODT takes `content.xml` and optional `styles.xml`. DOCX takes the document,
  styles, footnotes and endnotes in that order. Readable inputs go through
  the same split and import-plan checks as Markdown.
- `views` parses a [saved view](spec/datasets.md#data-018), writes it and
  parses it again. It checks the definition, stable output and the book
  and scope of each query. The seed tests also preview the queries, charts
  and layers against the sample novel.
- `annotations` checks that edits and saving preserve placed comments and
  suggestions, including the original text a suggestion would replace.

## When something fails

1. Read the failure and open the reported input in `fuzz/artifacts/<target>/`.
   The runner replays artifacts even after a failed run. It reports a missing
   status line, an unsuccessful exit or crashes that could not be reproduced.
   If a run fails or reports a crash, timeout or memory limit, the runner
   keeps and lists new or rewritten inputs that pass on replay. Copy those
   inputs somewhere safe before running again to investigate intermittent bugs.
   It keeps a separate `small-…` file only if minimization produced a shorter
   input that still fails at the same place.
2. Copy that input to `crates/longhand-fuzz/regressions/<target>/<what-it-was>`.
   `cargo nextest run -p longhand-fuzz` now fails, on the stable toolchain and
   in a debugger if you like.
3. Fix the bug, with a unit test beside the code where one says more than the
   input does.
4. Run `cargo xtask fuzz <target> --seconds 0` to replay and delete recognized
   crash inputs and minimized copies that now pass. The runner skips unrelated
   files, symlinks and directories. A regular run also cleans up old inputs
   that pass and looks for more failures.

One assertion can hide several bugs. To shrink every failing input by itself
and list what is left without repeats:

```sh
cargo run --release -p longhand-fuzz --example shrink -- export_markdown fuzz/artifacts/export_markdown/*
```

## Known limits

- `export_pdf` runs about 5 inputs a second and `language` about 1 (Typst and
  Harper under AddressSanitizer): give them hours, not minutes, before taking
  their silence for an answer.
- The app's own parsers (`crates/longhand`: the keymap, `config.toml`, times
  typed in a sheet) have no targets: they need GPUI.

## Adding a target

Add a function to `src/targets/` and re-export it under the target name in
`src/lib.rs`. Register it in `TARGETS` with seeds that use every part of its
input. Add its name in `src/tests.rs` and a file and a `[[bin]]` in `fuzz/`.
A test checks that they all agree. Keep state out of targets so an input
fails the same way alone.
