//! Fuzz targets for Longhand: functions that take arbitrary bytes, drive
//! one part of it with them, and panic when it breaks a promise.
//!
//! `cargo xtask fuzz` runs them under libFuzzer, through the small crate in
//! `fuzz/` (see `docs/fuzzing.md`). Being ordinary functions, they are also
//! linted with the workspace, and `cargo nextest` runs each one on its seeds
//! and on every input in `regressions/<target>/`, on the stable toolchain.

mod check;
mod input;
mod seeds;
mod targets;

pub use input::SEPARATOR;

/// One thing to fuzz.
pub struct Target {
    pub name: &'static str,
    /// What it checks, in a line.
    pub about: &'static str,
    /// Panics if the input shows a bug.
    pub run: fn(&[u8]),
    /// Inputs to start from.
    pub seeds: fn() -> Vec<Vec<u8>>,
    /// Words worth trying, for libFuzzer's dictionary.
    pub words: &'static [&'static str],
}

pub const TARGETS: &[Target] = &[
    Target {
        name: "prose",
        about: "Parsing a scene's Markdown; ranges the editor styles and conceals",
        run: targets::prose::run,
        seeds: seeds::prose,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "editing",
        about: "Italic, bold, scene break and quote commands; autocorrect",
        run: targets::editing::run,
        seeds: seeds::editing,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "motions",
        about: "Modal editing's motions and text objects",
        run: targets::editing::motions,
        seeds: seeds::editing,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "annotations",
        about: "Comments and revision marks through edits, saving and reading back",
        run: targets::annotations::run,
        seeds: seeds::annotations,
        words: seeds::JSON,
    },
    Target {
        name: "search",
        about: "Find and replace; entity mentions",
        run: targets::search::run,
        seeds: seeds::search,
        words: seeds::REGEX,
    },
    Target {
        name: "files",
        about: "The project's files: what parses survives being saved",
        run: targets::files::run,
        seeds: seeds::files,
        words: seeds::FILES,
    },
    Target {
        name: "structure",
        about: "Parts and chapters moved, deleted and given other levels",
        run: targets::structure::run,
        seeds: seeds::structure,
        words: seeds::FILES,
    },
    Target {
        name: "diffs",
        about: "Diffs of entities, records and texts",
        run: targets::files::diffs,
        seeds: seeds::diffs,
        words: seeds::FILES,
    },
    Target {
        name: "story",
        about: "Calendars, dates and offsets",
        run: targets::story::run,
        seeds: seeds::story,
        words: seeds::FILES,
    },
    Target {
        name: "themes",
        about: "Importing Helix, kitty, Ghostty and Longhand themes",
        run: targets::themes::run,
        seeds: seeds::themes,
        words: seeds::FILES,
    },
    Target {
        name: "import_rtf",
        about: "RTF to Markdown",
        run: targets::import::from_rtf,
        seeds: seeds::rtf,
        words: seeds::RTF,
    },
    Target {
        name: "import_docx",
        about: "Reading a DOCX manuscript and splitting it",
        run: targets::import::from_docx,
        seeds: seeds::docx,
        words: seeds::DOCX,
    },
    Target {
        name: "import_markdown",
        about: "Reading a Markdown manuscript and splitting it",
        run: targets::import::from_markdown,
        seeds: seeds::manuscripts,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "import_scrivener",
        about: "Planning a Scrivener import",
        run: targets::import::from_scrivener,
        seeds: seeds::scrivener,
        words: seeds::DOCX,
    },
    Target {
        name: "export_markdown",
        about: "Markdown export reads back as the same text",
        run: targets::export::roundtrip,
        seeds: seeds::prose,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "export_packages",
        about: "DOCX, ODT and EPUB exports are well-formed",
        run: targets::export::packages,
        seeds: seeds::titled,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "export_pdf",
        about: "The PDF export's Typst markup compiles",
        run: targets::export::pdf,
        seeds: seeds::titled,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "language",
        about: "Spelling and grammar ranges are in the prose",
        run: targets::language::run,
        seeds: seeds::prose,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "mcp",
        about: "An agent's messages to the MCP server",
        run: targets::mcp::run,
        seeds: seeds::mcp,
        words: seeds::MCP,
    },
];

pub fn target(name: &str) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.name == name)
}

/// Run one target on one input: what each libFuzzer binary does.
pub fn run(name: &str, data: &[u8]) {
    let target = target(name).expect("fuzz/fuzz_targets/ and TARGETS name the same targets");
    (target.run)(data);
}

#[cfg(test)]
mod tests;
