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

// Each libFuzzer binary links one function directly. Looking it up in
// TARGETS would pull every other target and its coverage counters into it.
pub use targets::{
    annotations::run as annotations, editing::{motions, run as editing},
    export::{packages as export_packages, pdf as export_pdf, roundtrip as export_markdown},
    files::{diffs, run as files, views},
    import::{
        from_docx as import_docx, from_markdown as import_markdown, from_odt as import_odt,
        from_rtf as import_rtf, from_scrivener as import_scrivener,
    },
    language::run as language, mcp::run as mcp, prose::run as prose, search::run as search,
    story::run as story, structure::run as structure, themes::run as themes,
};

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
        run: prose,
        seeds: seeds::prose,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "editing",
        about: "Formatted edits, scene and visible breaks, quote commands and autocorrect",
        run: editing,
        seeds: seeds::editing,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "motions",
        about: "Modal editing's motions and text objects",
        run: motions,
        seeds: seeds::motions,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "annotations",
        about: "Comments and suggestions through edits, saving and reading back",
        run: annotations,
        seeds: seeds::annotations,
        words: seeds::JSON,
    },
    Target {
        name: "search",
        about: "Find and replace; entity mentions",
        run: search,
        seeds: seeds::search,
        words: seeds::REGEX,
    },
    Target {
        name: "files",
        about: "The project's files: what parses survives being saved",
        run: files,
        seeds: seeds::files,
        words: seeds::FILES,
    },
    Target {
        name: "views",
        about: "Saved views keep their dataset queries, charts and layers",
        run: views,
        seeds: seeds::views,
        words: seeds::VIEWS,
    },
    Target {
        name: "structure",
        about: "Parts and chapters moved, deleted and given other levels",
        run: structure,
        seeds: seeds::structure,
        words: seeds::FILES,
    },
    Target {
        name: "diffs",
        about: "Diffs of entities, records and texts",
        run: diffs,
        seeds: seeds::diffs,
        words: seeds::FILES,
    },
    Target {
        name: "story",
        about: "Calendars, dates and offsets",
        run: story,
        seeds: seeds::story,
        words: seeds::FILES,
    },
    Target {
        name: "themes",
        about: "Importing Helix, kitty, Ghostty and Longhand themes",
        run: themes,
        seeds: seeds::themes,
        words: seeds::FILES,
    },
    Target {
        name: "import_rtf",
        about: "RTF to Markdown",
        run: import_rtf,
        seeds: seeds::rtf,
        words: seeds::RTF,
    },
    Target {
        name: "import_docx",
        about: "Reading a DOCX manuscript and splitting it",
        run: import_docx,
        seeds: seeds::docx,
        words: seeds::DOCX,
    },
    Target {
        name: "import_odt",
        about: "Reading an ODT manuscript and splitting it",
        run: import_odt,
        seeds: seeds::odt,
        words: seeds::ODT,
    },
    Target {
        name: "import_markdown",
        about: "Reading a Markdown manuscript and splitting it",
        run: import_markdown,
        seeds: seeds::manuscripts,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "import_scrivener",
        about: "Planning a Scrivener import",
        run: import_scrivener,
        seeds: seeds::scrivener,
        words: seeds::DOCX,
    },
    Target {
        name: "export_markdown",
        about: "Markdown export reads back as the same text",
        run: export_markdown,
        seeds: seeds::prose,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "export_packages",
        about: "DOCX, ODT and EPUB exports are well-formed",
        run: export_packages,
        seeds: seeds::titled,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "export_pdf",
        about: "The PDF export's Typst markup compiles",
        run: export_pdf,
        seeds: seeds::titled,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "language",
        about: "Spelling and grammar ranges are in the prose",
        run: language,
        seeds: seeds::prose,
        words: seeds::MARKDOWN,
    },
    Target {
        name: "mcp",
        about: "An agent's messages to the MCP server",
        run: mcp,
        seeds: seeds::mcp,
        words: seeds::MCP,
    },
];

pub fn target(name: &str) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.name == name)
}

#[cfg(test)]
mod tests;
