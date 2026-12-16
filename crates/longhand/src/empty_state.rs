//! What a view, a panel's tab or a section of the inspector shows while it
//! has nothing to show (`docs/design/ui/README.md#empty-places`): what the
//! place is for, buttons that do the first thing there is to do, and a link
//! to the manual.
//!
//! The words are all here ([`Empty::content`]), so they read alike; they
//! name no files or frontmatter. The buttons run commands, as the palette
//! would, so they show their keys.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::manual::HelpRequest;
use crate::workspace::Help;

/// A place with nothing in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Empty {
    /// The editor area with nothing open.
    Editor,
    /// No events and no scenes.
    Timeline,
    /// Events or scenes, none with a time: above their list.
    NothingDated,
    /// The timeline's Both order, which compares scenes.
    NoScenes,
    Knowledge,
    Threads,
    Findings,
    Sessions,
    Review,
    /// Spelling and grammar, with nothing open that has prose.
    Issues,
    /// History of a document, with none open.
    History,
    Commits,
    Search,
    /// The inspector, with nothing it can show.
    Inspector,
    /// A scene that names no entries.
    Mentions,
    /// An entry that no scene names.
    MentionedIn,
    Comments,
}

/// How much room the place has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    /// A whole view: centered.
    View,
    /// A tab of the bottom panel.
    Panel,
    /// A section of the inspector.
    Section,
}

struct Content {
    /// What the place is for, and what brings something into it.
    text: &'static str,
    /// Labels, and the commands they run.
    buttons: &'static [(&'static str, &'static str)],
    /// The section of the manual about the place.
    manual: &'static str,
}

const NEW_EVENT: (&str, &str) = ("New event…", "workspace::NewEvent");
const NEW_ENTRY: (&str, &str) = ("New entry…", "workspace::NewEntity");
const NEW_SCENE: (&str, &str) = ("New scene", "workspace::NewScene");
const GO_TO_SCENE: (&str, &str) = ("Go to scene…", "picker::Scenes");

impl Empty {
    #[cfg(test)]
    const ALL: [Self; 17] = [
        Self::Editor,
        Self::Timeline,
        Self::NothingDated,
        Self::NoScenes,
        Self::Knowledge,
        Self::Threads,
        Self::Findings,
        Self::Sessions,
        Self::Review,
        Self::Issues,
        Self::History,
        Self::Commits,
        Self::Search,
        Self::Inspector,
        Self::Mentions,
        Self::MentionedIn,
        Self::Comments,
    ];

    fn content(self) -> Content {
        match self {
            Self::Editor => Content {
                text: "Nothing is open. Pick something in the binder to read and edit it here.",
                buttons: &[NEW_SCENE, ("Go to anything…", "picker::Everything")],
                manual: "getting-started.md#the-window",
            },
            Self::Timeline => Content {
                text: "The timeline shows when things happen: your scenes, and the events behind them, in the order \
                       of the story.",
                buttons: &[NEW_EVENT, NEW_SCENE],
                manual: "story.md#the-timeline",
            },
            Self::NothingDated => Content {
                text: "The timeline shows when things happen. Nothing here has a time yet: add an event, or select \
                       a scene below and fill in When in the inspector.",
                buttons: &[NEW_EVENT],
                manual: "story.md#the-timeline",
            },
            Self::NoScenes => Content {
                text: "Both sets the scenes as they happen beside the same scenes as they are read. There are no \
                       scenes yet.",
                buttons: &[NEW_SCENE],
                manual: "story.md#the-timeline",
            },
            Self::Knowledge => Content {
                text: "The knowledge matrix shows who knows what, and when they learn it. It starts with a fact: \
                       something true in the story that not everyone knows.",
                buttons: &[("New fact…", "workspace::NewFact")],
                manual: "story.md#the-knowledge-matrix",
            },
            Self::Threads => Content {
                text: "The thread graph shows each plot line as a row of its events, and where the lines meet.",
                buttons: &[("New thread…", "workspace::NewThread"), NEW_EVENT],
                manual: "story.md#the-thread-graph",
            },
            Self::Findings => Content {
                text: "Findings are problems in the story to come back to: a contradiction, a loose end, something \
                       unexplained. Note one about a passage yourself, or ask an agent to look for them.",
                buttons: &[("New finding…", "workspace::NewFinding")],
                manual: "story.md#findings",
            },
            Self::Sessions => Content {
                text: "Your writing sessions are listed here. One starts when you change a scene.",
                buttons: &[GO_TO_SCENE],
                manual: "goals.md",
            },
            Self::Review => Content {
                text: "Nothing to review. What agents propose and ask about shows here, and whatever was based on a \
                       scene that has changed since.",
                buttons: &[],
                manual: "agents.md#review",
            },
            Self::Issues => Content {
                text: "Spelling and grammar issues of what is open show here. Open a scene, an entry or a note.",
                buttons: &[GO_TO_SCENE],
                manual: "annotations.md#spelling-and-grammar",
            },
            Self::History => Content {
                text: "The earlier versions of what is open show here, to compare and restore. Nothing with a \
                       history is open.",
                buttons: &[("Go to anything…", "picker::Everything")],
                manual: "files.md#history",
            },
            Self::Commits => Content {
                text: "No versions yet. Longhand keeps one after every pause in your writing, and whenever you ask.",
                buttons: &[("Checkpoint…", "workspace::Checkpoint")],
                manual: "files.md#when-longhand-commits",
            },
            Self::Search => Content {
                text: "Type to search the manuscript, the Codex, or everything.",
                buttons: &[],
                manual: "writing.md#find-and-replace-in-the-project",
            },
            Self::Inspector => Content {
                text: "The details of what is open show here. Open a scene or an entry.",
                buttons: &[GO_TO_SCENE],
                manual: "structure.md#the-inspector",
            },
            Self::Mentions => Content {
                text: "The entries this scene names are listed here. None yet.",
                buttons: &[NEW_ENTRY],
                manual: "codex.md#links-in-the-manuscript",
            },
            Self::MentionedIn => Content {
                text: "The scenes that name this entry are listed here. None yet.",
                buttons: &[],
                manual: "codex.md#links-in-the-manuscript",
            },
            Self::Comments => Content {
                text: "Open comments and suggestions on this scene are listed here. None now.",
                buttons: &[("Add comment…", "scene_editor::AddComment")],
                manual: "annotations.md#comments-and-suggestions",
            },
        }
    }

    /// The place's text, buttons and link, laid out for the room it has.
    pub fn render(self, room: Room, cx: &App) -> AnyElement {
        let content = self.content();
        let muted = cx.theme().muted_foreground;
        let buttons = content.buttons.iter().filter_map(|&(label, name)| {
            let action = cx.build_action(name, None).ok()?;
            let disabled = crate::editor::ProseSelection::shown(cx).lacks(name).is_some();
            let tooltip = if disabled {
                "Select text in the scene to comment on it.".into()
            } else {
                crate::keys::tooltip(label.trim_end_matches('…'), action.as_ref(), cx)
            };
            let button = Button::new(SharedString::from(format!("empty-{name}"))).outline().label(label);
            let button = if room == Room::View { button.small() } else { button.xsmall() };
            let button = button
                .disabled(disabled)
                .tooltip(tooltip)
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx));
            Some(div().debug_selector(move || format!("empty-{name}")).child(button))
        });
        let section = content.manual;
        let more = Button::new(SharedString::from(format!("empty-manual-{section}")))
            .link()
            .label("Learn more")
            .tooltip("Read about it in the manual")
            .on_click(move |_, window, cx| {
                cx.set_global(HelpRequest(section));
                window.dispatch_action(Box::new(Help), cx);
            });
        let more = if room == Room::View { more.small() } else { more.xsmall() };
        let more = div().debug_selector(move || format!("empty-manual-{section}")).child(more);
        let row = h_flex().flex_wrap().gap_2().children(buttons).child(more);
        let text = div().text_sm().text_color(muted).child(content.text);
        match room {
            Room::View => div()
                .w_full()
                .flex()
                .justify_center()
                .px_6()
                .py_8()
                .child(v_flex().max_w(px(440.)).gap_4().items_center().child(text.text_center()).child(row))
                .into_any_element(),
            Room::Panel => v_flex().px_3().py_2().gap_2().max_w(px(640.)).child(text).child(row).into_any_element(),
            Room::Section => {
                v_flex().px_1().gap_1().child(text).child(row).into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::Empty;

    /// Every button runs a command, and every link leads to a section.
    #[gpui::test]
    fn what_empty_places_offer_exists(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::init_with(crate::config::Config::default(), None, cx);
            for empty in Empty::ALL {
                let content = empty.content();
                for (label, name) in content.buttons {
                    assert!(cx.build_action(name, None).is_ok(), "{empty:?}: {label} runs {name}");
                }
                let (file, anchor) = content.manual.split_once('#').unwrap_or((content.manual, ""));
                let chapter = crate::manual::chapters().iter().find(|c| c.file == file);
                let chapter = chapter.unwrap_or_else(|| panic!("{empty:?}: no chapter {file}"));
                let sections = crate::manual::sections(chapter.source);
                assert!(sections.iter().any(|s| s.anchor == anchor), "{empty:?}: no section {}", content.manual);
            }
        });
    }

    #[test]
    fn empty_places_name_no_files() {
        for empty in Empty::ALL {
            let text = empty.content().text;
            for word in [".toml", ".md", "frontmatter", "["] {
                assert!(!text.contains(word), "{empty:?} says {word}: {text}");
            }
        }
    }

    #[test]
    fn empty_places_use_the_settled_words() {
        crate::wording::check(Empty::ALL.map(|empty| empty.content().text.to_owned()));
    }
}
