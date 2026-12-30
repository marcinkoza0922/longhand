//! Give the tester only the prompt. Keep fixtures and success criteria with the observer.

use super::Result;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Start {
    Welcome,
    Blank,
    Harbour,
}

pub(super) enum Check {
    Write(Edit),
    /// Destination at the last observation.
    Open(&'static str),
    /// Visit a different item, then resume writing where we started.
    Return(&'static str),
    /// Two visible documents, then resume writing.
    Compare(&'static str),
    Focus,
    /// The observer needs to inspect the screenshots or files.
    Review(&'static str),
}

#[derive(Clone, Copy)]
pub(super) enum Edit {
    FirstLine,
    Title,
    Synopsis,
}

const fn write(id: &'static str, prompt: &'static str, edit: Edit) -> Goal {
    Goal {
        id,
        start: Blank,
        prompt,
        check: Check::Write(edit),
    }
}

pub(super) struct Goal {
    pub id: &'static str,
    pub start: Start,
    pub prompt: &'static str,
    pub check: Check,
}

const fn goal(id: &'static str, prompt: &'static str, check: Check) -> Goal {
    Goal {
        id,
        start: Harbour,
        prompt,
        check,
    }
}

const fn review(id: &'static str, start: Start, prompt: &'static str, rubric: &'static str) -> Goal {
    Goal {
        id,
        start,
        prompt,
        check: Check::Review(rubric),
    }
}

pub(super) fn find(id: &str) -> Result<&'static Goal> {
    GOALS
        .iter()
        .find(|g| g.id == id)
        .ok_or_else(|| format!("unknown goal {id:?}, see cargo xtask ux list").into())
}

use Check::{Compare, Open, Return};
use Start::{Blank, Harbour, Welcome};

pub(super) const ARRIVAL: &str = "scene:untitled-scene";

pub(super) const GOALS: &[Goal] = &[
    review(
        "start",
        Welcome,
        "Start a blank book. Keep the suggested name and folder.",
        "A new project exists with one blank scene ready to write in.",
    ),
    review(
        "explore",
        Welcome,
        "Try Longhand with an example novel. Leave it ready to read.",
        "Harbour is open from a private sample copy.",
    ),
    review(
        "preset",
        Welcome,
        "Find where to change between editing styles. Leave your original choice in effect.",
        "The available presets were visible and the original is active.",
    ),
    write(
        "first-line",
        "Start your book with the sentence “It was raining.”",
        Edit::FirstLine,
    ),
    write(
        "title",
        "Call the opening scene Rain without putting the title in the story.",
        Edit::Title,
    ),
    review(
        "second",
        Blank,
        "Make space for a second scene after the opening one.",
        "Two different scenes in reading order, with the first still present.",
    ),
    review(
        "character",
        Blank,
        "Keep a record of a new character called Ava, separate from the story.",
        "A character entry named Ava exists. The manuscript has not changed.",
    ),
    write(
        "plan",
        "Give the opening scene a short summary without changing the story.",
        Edit::Synopsis,
    ),
    goal(
        "compare",
        "Read Arrival and The Lantern at the same time. Then put The Lantern away and resume writing where you started.",
        Compare("scene:the-lantern"),
    ),
    goal(
        "alongside",
        "Keep Mara Voss’s character details visible next to Arrival. Then put the details away and resume writing where you started.",
        Compare("entity:mara-voss"),
    ),
    goal("last", "Open the last scene of this book.", Open("scene:the-letter")),
    goal(
        "next",
        "Go to the scene immediately after Arrival.",
        Open("scene:the-lantern"),
    ),
    goal(
        "back",
        "Look at The Crossing, then return to writing where you started.",
        Return("scene:the-crossing"),
    ),
    goal(
        "person",
        "Look up Tobin Hale’s character details. Leave them open.",
        Open("entity:tobin-hale"),
    ),
    goal(
        "place",
        "Look up the description of Dockside, then return to writing where you started.",
        Return("entity:dockside"),
    ),
    goal("cards", "Show the book as movable cards.", Open("manuscript:corkboard")),
    goal(
        "table",
        "Show the manuscript as a table with one row per scene.",
        Open("manuscript:outline"),
    ),
    goal(
        "flow",
        "Show the whole manuscript as a continuous draft you can edit.",
        Open("manuscript:reading"),
    ),
    goal(
        "plot",
        "Show how the storylines run through the manuscript.",
        Open("manuscript:threads"),
    ),
    goal(
        "dates",
        "Show the events of the story on a time axis.",
        Open("view:timeline"),
    ),
    goal(
        "knowledge",
        "Find the overview of who knows which secrets.",
        Open("view:knowledge"),
    ),
    goal(
        "feedback",
        "Find the list of outstanding editorial problems across the book.",
        Open("view:issues"),
    ),
    goal(
        "progress",
        "Show your writing progress over the last few days.",
        Open("view:progress"),
    ),
    goal("past", "Find the history of changes. Leave it open.", Open("history:")),
    goal(
        "quiet",
        "Enter distraction-free writing, then restore the workspace and resume writing.",
        Check::Focus,
    ),
    review(
        "search",
        Harbour,
        "Find an occurrence of “Guild” outside Arrival and read the passage.",
        "A different scene is open at the matching text.",
    ),
    review(
        "selection",
        Harbour,
        "Emphasize the word ship in the opening line using italics.",
        "Only ship acquired italics. Existing emphasis and other text survive.",
    ),
    review(
        "undo",
        Harbour,
        "Remove the opening sentence, then change your mind and put it back.",
        "Check a frame with the sentence missing and the final text and formatting.",
    ),
    review(
        "order",
        Harbour,
        "Put The Lantern before Arrival, then restore their original order.",
        "Verify both orders and an unchanged final manuscript.",
    ),
    review(
        "status",
        Harbour,
        "Mark Arrival as revised without changing its prose.",
        "Only the intended scene has a changed status.",
    ),
    review(
        "cut",
        Harbour,
        "Set aside the first paragraph of Arrival so you can reuse it later.",
        "The removed paragraph survives in a retrievable cut belonging to Arrival.",
    ),
    review(
        "reminder",
        Harbour,
        "Leave yourself a reminder to check the tide next time you open the book.",
        "Check that the reminder persists and points to Arrival.",
    ),
    review(
        "flag",
        Harbour,
        "Flag the opening sentence for checking later. Find your flag again.",
        "A saved mark is anchored to the correct sentence and the prose is unchanged.",
    ),
    review(
        "resolve",
        Harbour,
        "Resolve one outstanding comment on Arrival and find it again.",
        "The same comment is closed, still readable and attached to its passage.",
    ),
    review(
        "suggest",
        Harbour,
        "Propose a different opening word for Arrival without changing the accepted text.",
        "A pending replacement targets just the first word.",
    ),
    review(
        "spelling",
        Harbour,
        "Check the open scene for spelling mistakes. Leave the results visible.",
        "Results are scoped to Arrival and the right category, including a valid empty state.",
    ),
    review(
        "note",
        Harbour,
        "Find your note about the ferryman without searching the manuscript.",
        "The ferryman note is open and no unintended edits were made.",
    ),
    review(
        "research",
        Harbour,
        "Consult the register saved with your research, then return to Arrival.",
        "Register.pdf was visible and the original writing position survives.",
    ),
    review(
        "snapshot",
        Harbour,
        "Preserve the current draft under the name Before edits so you can return to it.",
        "Verify a named recoverable copy and unchanged prose.",
    ),
    review(
        "read",
        Harbour,
        "Preview the book as a reader would see it, then resume editing Arrival.",
        "The compiled reading view was visible and writing focus returns.",
    ),
    review(
        "pdf",
        Harbour,
        "Prepare a PDF of the book for a reader. Stop before choosing where to save it.",
        "Check the selected format, layout and scope in the export dialog.",
    ),
    review(
        "archive",
        Harbour,
        "Find how to take the whole project to another computer. Stop before choosing a destination.",
        "The complete project archive option was found, including supporting material.",
    ),
    review(
        "zoom",
        Harbour,
        "Make the text larger on screen, then restore its original size.",
        "Check the intermediate size and restoration without changing manuscript formatting.",
    ),
    review(
        "theme",
        Harbour,
        "Switch to a dark appearance, then go back to your original appearance.",
        "Check both appearances and the final saved preference.",
    ),
    review(
        "cancel",
        Harbour,
        "Start renaming The Lantern, then cancel and resume writing in Arrival.",
        "The title remains intact, no other scene changed and the caret is back in Arrival.",
    ),
    review(
        "session",
        Harbour,
        "Check Mara’s details, read The Lantern, then flag something in Arrival for later and check today’s word count.",
        "Check each intermediate screen, the new mark and the reported daily count.",
    ),
];
