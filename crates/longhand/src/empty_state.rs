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
                text: "Select an item in the binder to get started.",
                buttons: &[NEW_SCENE, ("Go to anything…", "picker::Everything")],
                manual: "getting-started.md#the-window",
            },
            Self::Timeline => Content {
                text: "Add a scene or event to start your timeline.",
                buttons: &[NEW_EVENT, NEW_SCENE],
                manual: "story.md#the-timeline",
            },
            Self::NothingDated => Content {
                text: "Add an event or select a scene below and set its Time in the inspector. \
                       If Time is hidden, choose More.",
                buttons: &[NEW_EVENT],
                manual: "story.md#the-timeline",
            },
            Self::NoScenes => Content {
                text: "Add scenes to compare story order with reading order.",
                buttons: &[NEW_SCENE],
                manual: "story.md#the-timeline",
            },
            Self::Knowledge => Content {
                text: "Select an existing fact, field or event from your Codex entries to track who knows it.",
                buttons: &[("Select fact…", "workspace::TrackCodexFact")],
                manual: "story.md#the-knowledge-matrix",
            },
            Self::Threads => Content {
                text: "Create a thread to trace a plotline and see where it intersects with others.",
                buttons: &[("New thread…", "workspace::NewThread"), NEW_EVENT],
                manual: "story.md#the-thread-graph",
            },
            Self::Findings => Content {
                text: "Select a passage to flag a contradiction or loose end, or ask an agent to look for problems.",
                buttons: &[("New finding…", "workspace::NewFinding")],
                manual: "story.md#findings",
            },
            Self::Sessions => Content {
                text: "Edit a scene to start a writing session.",
                buttons: &[GO_TO_SCENE],
                manual: "goals.md",
            },
            Self::Review => Content {
                text: "No comments, suggestions, proposals or stale items to review.",
                buttons: &[],
                manual: "agents.md#review",
            },
            Self::Issues => Content {
                text: "Open a scene, entry or note to check spelling and grammar.",
                buttons: &[GO_TO_SCENE],
                manual: "annotations.md#spelling-and-grammar",
            },
            Self::History => Content {
                text: "Open a document to compare or restore earlier versions.",
                buttons: &[("Go to anything…", "picker::Everything")],
                manual: "files.md#history",
            },
            Self::Commits => Content {
                text: "No versions yet. Longhand saves a version when you pause writing or create a checkpoint.",
                buttons: &[("Checkpoint…", "workspace::Checkpoint")],
                manual: "files.md#when-longhand-commits",
            },
            Self::Search => Content {
                text: "Enter a search term.",
                buttons: &[],
                manual: "writing.md#find-and-replace-in-the-project",
            },
            Self::Inspector => Content {
                text: "Select a scene or entry to see its details.",
                buttons: &[GO_TO_SCENE],
                manual: "structure.md#the-inspector",
            },
            Self::Mentions => Content {
                text: "No Codex entries mentioned yet.",
                buttons: &[NEW_ENTRY],
                manual: "codex.md#links-in-the-manuscript",
            },
            Self::MentionedIn => Content {
                text: "No scenes mention this entry yet.",
                buttons: &[],
                manual: "codex.md#links-in-the-manuscript",
            },
            Self::Comments => Content {
                text: "No open comments or suggestions. Select text in the scene to add one.",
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
            .ghost()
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
