# Fuzzing

Longhand reads files it didn't write (imports, themes, hand-edited project
files, an agent's messages) and hands byte ranges of the writer's prose to the
editor. Fuzzing looks for the input that makes it panic, hang, or quietly
change what the writer wrote.

```sh
cargo xtask fuzz --list                 # the targets
cargo xtask fuzz                        # all of them, a minute each
cargo xtask fuzz prose mcp --seconds 600
cargo xtask fuzz files --seconds 0      # look again at the failures found before
```

It needs `rustup toolchain install nightly` and `cargo install cargo-fuzz`.
The first build takes several minutes: every dependency is built again with
AddressSanitizer.

## Parts

- `crates/longhand-fuzz`: the targets, ordinary functions from bytes to
  nothing that panic when a promise is broken. `TARGETS` in `src/lib.rs` lists
  them; each module in `src/targets/` says how it reads its input. Seeds and
  dictionary words are in `src/seeds.rs`.
- `fuzz/`: a libFuzzer binary per target, as `cargo fuzz` wants them. It is a
  workspace of its own, since it needs nightly.
- `cargo xtask fuzz` (`crates/xtask/src/fuzz.rs`): builds, runs several
  targets at once, carries on after a crash, then groups the failures by where
  they panic and shrinks one input of each.

`fuzz/corpus/` (inputs worth keeping between runs) and `fuzz/artifacts/`
(inputs that failed) are ignored by git.

## What targets check

Not panicking is the least of it. A target checks what the code's own docs
promise: ranges can be sliced out of the text, a file that parses survives
being saved, reverting every mark of a revision pass gives the prose back, an
exported package is well-formed, an agent can't write outside the project. When
a check fails, decide which is wrong, the code or the promise, and fix that.

## When something fails

1. Read the failure: the place, the message and a small input
   (`fuzz/artifacts/<target>/small-…`).
2. Copy that input to `crates/longhand-fuzz/regressions/<target>/<what-it-was>`.
   `cargo nextest run -p longhand-fuzz` now fails, on the stable toolchain and
   in a debugger if you like.
3. Fix the bug, with a unit test beside the code where one says more than the
   input does.
4. `cargo xtask fuzz <target>`: inputs that no longer fail are deleted, and the
   fuzzer looks for the next.

One assertion can hide several bugs. To shrink every failing input by itself
and list what is left without repeats:

```sh
cargo run --release -p longhand-fuzz --example shrink -- export_markdown fuzz/artifacts/export_markdown/*
```

## Known limits

- `export_markdown` still finds, after some hundred thousand inputs, italic and
  bold packed together inside one word (`a****a***{**{***`). The export has no
  unambiguous way to write them, and a stray `*` or `_` reads back as text.
- `export_pdf` runs about 5 inputs a second and `language` about 1 (Typst and
  Harper under AddressSanitizer): give them hours, not minutes, before taking
  their silence for an answer.
- The app's own parsers (`crates/longhand`: the keymap, `config.toml`, times
  typed in a sheet) have no targets: they need GPUI.

## Adding a target

Add a function to `src/targets/`, an entry in `TARGETS` with seeds that use
every part of its input, its name in `src/tests.rs`, and a file and a `[[bin]]`
in `fuzz/`; a test checks that they all agree. Keep state out of targets: an
input must fail the same way alone.
