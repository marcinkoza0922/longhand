//! Default `config.toml` template with comments describing every setting and
//! its default value, written when a configuration directory has no file yet.

use std::path::Path;

/// Default `config.toml` with every setting commented out at its default value.
///
/// Leaving settings commented out keeps the file minimal while documenting the
/// full set of keys and defaults for writers who prefer editing by hand.
pub const DEFAULT_CONFIG: &str = r#"# Longhand user configuration (~/.config/longhand/config.toml)
#
# Every setting below is commented out at its default value. Uncomment a line
# to change it; comment it out or remove it to return to the default.
# Changes saved from the Settings page keep your comments here.

# [theme]
# Color theme, or leave unset to follow the system appearance.
# name = "Longhand Light"
# Theme used in light mode when following the system.
# light = "Longhand Light"
# Theme used in dark mode when following the system.
# dark = "Longhand Dark"

# [prose]
# Writing page appearance ("theme", "white", "sepia" or "dark").
# page = "theme"
# Font family for scenes, "system-serif", or leave unset for Source Serif 4.
# font = "Source Serif 4"
# Prose font size in px (8 to 72).
# size = 17.0
# Line spacing as a multiple of the font size (1.0 to 3.0).
# line_height = 1.6
# Characters per line (20 to 200). Leave unset to fit the window (70 to 140).
# measure = 75.0
# Space between paragraphs in lines (0.1 to 3.0).
# paragraph_spacing = 0.5

# [editor]
# Show the word count beside the title in scenes and Continuous draft.
# pane_word_count = true
# Replace straight quotes, -- and ... with curly quotes, dashes and ellipses.
# autocorrect = true
# Keep the cursor's line in the middle of the editor.
# typewriter = false
# Caret animation style: "blink", "slow", or "steady".
# caret_blink = "blink"

# [focus]
# Make the window fullscreen when entering focus mode.
# fullscreen = true
# Hide marks (links, comments, spelling, issues) in focus mode.
# clean_page = true
# Text that stays bright around the cursor: "paragraph", "sentence", or "none".
# dim = "paragraph"
# Characters per line in focus mode (20 to 200). Leave unset to fit the window.
# measure = 75.0
# Show a faint corner word count in focus mode that fades while typing.
# word_count = true

# [keymap]
# Keymap preset: "standard", "helix", or "vim".
# preset = "standard"
# Key that starts leader bindings in Helix and Vim presets.
# leader = "space"

# [startup]
# Parent folder for new projects and Open project. Empty uses Documents/Longhand Projects.
# projects_dir = ""
# View opened inside a project (projects can override this):
# "last-position", "progress", "timeline", "issues", "corkboard", "outline", or "none".
# open = "last-position"
# What opens when Longhand starts without a project: "welcome" or "last-project".
# launch = "welcome"

# [agents]
# Default agent prepared by Open agent. Leave unset to choose on first use.
# default = "codex"
# Hide the Open agent button (keeps it in Story › Agent and the palette).
# hide_button = false
# Terminal for command-line agents: "xdg-terminal-exec", "konsole",
# "gnome-terminal", "kitty", "alacritty", "ghostty", "wezterm", or "xterm".
# Leave unset for automatic detection.
# terminal = "kitty"
# Use the older OpenCode v1 MCP settings format.
# opencode_v1 = false
# Override agent commands with absolute paths (e.g. "codex=/opt/bin/codex").
# paths = []
# Custom tool command name or absolute path.
# program = ""
# Arguments for the custom tool ({project} expands to the project folder).
# arguments = []
# Project setup format for a custom tool:
# "codex", "claude", "agy", "hermes", "pi", or "opencode".
# Leave unset for instructions and skills only.
# setup = "codex"

# [export]
# Legal name shown above your contact details on the standard manuscript cover.
# legal_name = ""
# Address, email, and phone lines for the manuscript cover.
# contact = []
# Page size: "letter" or "a4". Leave unset to use your locale's paper size.
# page = "letter"
# Standard manuscript font: "times" or "courier".
# font = "times"

# [files]
# First action in the file chooser: "copy" or "link".
# preferred = "copy"
# Confirm copies of dropped files above the project's single-file limit.
# ask_on_large_drops = true

# [images]
# How to save new research images: "ask", "keep", "webp", or "jpeg".
# convert = "ask"
# Longest edge limit in px: "ask", "keep", 1280, 1920, 2560, or 3840.
# downscale = "ask"
# WebP and JPEG quality (1 to 100).
# quality = 85
"#;

/// Write [`DEFAULT_CONFIG`] to `dir/config.toml` if it doesn't exist yet.
///
/// Errors are logged to stderr so a read-only config directory never stops
/// Longhand from opening.
pub fn ensure_default(dir: &Path) {
    let path = dir.join("config.toml");
    if path.exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(dir) {
        eprintln!("longhand: config: {}: {e}", dir.display());
        return;
    }
    if let Err(e) = std::fs::write(&path, DEFAULT_CONFIG) {
        eprintln!("longhand: config: {}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn default_config_parses_to_defaults() {
        let parsed: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
        assert_eq!(parsed, Config::default());
    }

    #[test]
    fn default_config_documents_every_key_and_parses_uncommented() {
        let mut section = String::new();
        let mut documented = Vec::new();
        let mut uncommented = String::new();

        for line in DEFAULT_CONFIG.lines() {
            let Some(rest) = line.strip_prefix("# ") else {
                uncommented.push_str(line);
                uncommented.push('\n');
                continue;
            };
            if rest.starts_with('[') && rest.ends_with(']') {
                section = rest.trim_matches(['[', ']']).to_owned();
                uncommented.push_str(rest);
                uncommented.push('\n');
            } else if let Some((key, value)) = rest.split_once(" = ")
                && !key.contains(' ')
                && !section.is_empty()
            {
                let _ = value;
                documented.push(format!("{section}.{key}"));
                uncommented.push_str(rest);
                uncommented.push('\n');
            }
        }

        let accepted = crate::settings::keys::keys_of::<Config>();
        for key in &accepted {
            assert!(
                documented.contains(key),
                "config.toml template is missing `{key}`"
            );
        }
        for key in &documented {
            assert!(
                accepted.contains(key),
                "config.toml template has unknown key `{key}`"
            );
        }

        let parsed: Config = toml::from_str(&uncommented)
            .unwrap_or_else(|e| panic!("uncommented DEFAULT_CONFIG failed to parse: {e}\n{uncommented}"));
        assert_eq!(parsed.prose.size, Config::default().prose.size);
        assert_eq!(parsed.prose.line_height, Config::default().prose.line_height);
        assert_eq!(parsed.prose.paragraph_spacing, Config::default().prose.paragraph_spacing);
        assert_eq!(parsed.editor, Config::default().editor);
        assert_eq!(parsed.focus.fullscreen, Config::default().focus.fullscreen);
        assert_eq!(parsed.focus.clean_page, Config::default().focus.clean_page);
        assert_eq!(parsed.focus.dim, Config::default().focus.dim);
        assert_eq!(parsed.focus.word_count, Config::default().focus.word_count);
        assert_eq!(parsed.keymap, Config::default().keymap);
        assert_eq!(parsed.startup, Config::default().startup);
        assert_eq!(parsed.export.legal_name, Config::default().export.legal_name);
        assert_eq!(parsed.export.contact, Config::default().export.contact);
        assert_eq!(parsed.export.font, Config::default().export.font);
        assert_eq!(parsed.images, Config::default().images);
    }

    #[test]
    fn ensure_default_writes_only_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        ensure_default(dir.path());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);

        std::fs::write(&path, "# Custom\n").unwrap();
        ensure_default(dir.path());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Custom\n");
    }
}
