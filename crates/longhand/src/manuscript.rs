//! The Manuscript document (`docs/design/ui/views/manuscript.md`): the whole
//! novel as cards ([`corkboard`]), as a table ([`outline`]) or as pages to
//! read ([`reading`]), with a dropdown between them.
//!
//! [`model`] works out what the first two show. The views hold no edits of
//! their own: what the writer changes in one is handed to the workspace at
//! once ([`StoryEvent::SceneMeta`]), as the inspector does.

mod cards;
mod controls;
pub mod corkboard;
pub mod model;
pub mod outline;
pub mod reading;

use gpui_kit::*;
use longhand_core::scene::SceneMeta;
use longhand_core::{Project, Slug};

use self::corkboard::Corkboard;
use self::model::{Manuscript, Pending, Planning};
use self::outline::OutlineView;
use self::reading::ReadingView;
use crate::binder::{BinderRef, ManuscriptView};
use crate::story::StoryEvent;
use crate::view_switcher::ManuscriptSwitcher;

/// The context of a card's or a cell's text field, in place of the view's:
/// the view's keys are letters too, which are text there.
pub const FIELD_CONTEXT: &str = "SceneField";

actions!(
    manuscript_view,
    [
        MoveUp,
        MoveDown,
        MoveLeft,
        MoveRight,
        MoveFirst,
        MoveLast,
        MovePageUp,
        MovePageDown,
        /// Open the selected scene.
        OpenSelected,
        /// Edit the selected card's synopsis, or the outline's selected cell.
        EditSelected,
        /// Keep what was typed and go back to the cards or the rows.
        StopEditing,
        /// While reading: go to the next scene, or the previous.
        NextScene,
        PreviousScene,
        /// Sort the outline by the selected column, then the other way, then not at all.
        SortByColumn,
        /// Choose or remove one of the shared filters.
        FilterScenes,
        ClearFilters,
        ToggleCompactCards,
        ChooseCardDetails,
        ChooseColumns,
        ToggleThreadLegend,
    ]
);

/// One of the views, open.
#[derive(Clone)]
pub enum ManuscriptDoc {
    Corkboard(Entity<Corkboard>),
    Outline(Entity<OutlineView>),
    /// The whole manuscript or one section of it.
    Reading(Entity<ReadingView>),
}

impl ManuscriptDoc {
    pub fn view(&self) -> ManuscriptView {
        match self {
            Self::Corkboard(_) => ManuscriptView::Corkboard,
            Self::Outline(_) => ManuscriptView::Outline,
            Self::Reading(_) => ManuscriptView::Reading,
        }
    }

    pub fn entity_id(&self) -> EntityId {
        match self {
            Self::Corkboard(v) => v.entity_id(),
            Self::Outline(v) => v.entity_id(),
            Self::Reading(v) => v.entity_id(),
        }
    }

    pub fn element(&self) -> AnyElement {
        match self {
            Self::Corkboard(v) => v.clone().into_any_element(),
            Self::Outline(v) => v.clone().into_any_element(),
            Self::Reading(v) => v.clone().into_any_element(),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.read(cx).focus_handle(cx).focus(window, cx),
            Self::Outline(v) => v.read(cx).focus_handle(cx).focus(window, cx),
            Self::Reading(v) => v.read(cx).focus_handle(cx).focus(window, cx),
        }
    }

    pub fn set_switcher(&self, switcher: Entity<ManuscriptSwitcher>, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |v, _| v.set_switcher(switcher)),
            Self::Outline(v) => v.update(cx, |v, _| v.set_switcher(switcher)),
            Self::Reading(v) => v.update(cx, |v, _| v.set_switcher(switcher)),
        }
    }

    /// The selected scene, for the inspector and the binder. Nothing is
    /// selected while reading.
    pub fn selected(&self, cx: &App) -> Option<BinderRef> {
        match self {
            Self::Corkboard(_) | Self::Outline(_) => self.place(cx).map(BinderRef::Scene),
            Self::Reading(_) => None,
        }
    }

    /// The scene the writer is at: the one selected, or the one at the top of
    /// the page.
    pub fn place(&self, cx: &App) -> Option<Slug> {
        match self {
            Self::Corkboard(v) => v.read(cx).selected().cloned(),
            Self::Outline(v) => v.read(cx).selected().cloned(),
            Self::Reading(v) => v.read(cx).top_scene().cloned(),
        }
    }

    /// Whether scenes are selected and edited in it, rather than read.
    pub fn has_scenes(&self) -> bool {
        match self {
            Self::Corkboard(_) | Self::Outline(_) => true,
            Self::Reading(_) => false,
        }
    }

    /// Select a scene and bring it into view.
    pub fn reveal(&self, scene: &Slug, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.reveal(scene, cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.reveal(scene, cx)),
            Self::Reading(v) => v.update(cx, |v, cx| v.reveal(scene, cx)),
        }
    }

    pub fn shows(&self, scene: &Slug, cx: &App) -> bool {
        match self {
            Self::Corkboard(v) => v.read(cx).shows(scene),
            Self::Outline(v) => v.read(cx).shows(scene),
            Self::Reading(_) => false,
        }
    }

    /// Describe the scene just made and selected: its synopsis on the card,
    /// its title in the outline.
    pub fn edit_new(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.edit_synopsis(window, cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.edit_title(window, cx)),
            Self::Reading(_) => {}
        }
    }

    /// Show the project as it is now, with the edits not written yet.
    pub fn project_changed(&self, project: &Project, pending: &Pending, planning: &Planning, target: &BinderRef, cx: &mut App) {
        let scope = if let BinderRef::Section(id) = target { Some(id) } else { None };
        let book = || Manuscript { planning: planning.clone(), ..Manuscript::in_section(project, pending, scope) };
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.project_changed(book(), cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.project_changed(book(), cx)),
            Self::Reading(v) => v.update(cx, |v, cx| v.project_changed(project, cx)),
        }
    }

    /// What it remembers between runs.
    pub fn view_state(&self, cx: &App) -> toml::Table {
        match self {
            Self::Corkboard(v) => v.read(cx).view_state(),
            Self::Reading(_) => toml::Table::new(),
            Self::Outline(v) => v.read(cx).view_state(),
        }
    }
}

/// What both views send for a scene's details as edited in them.
fn edited(before: &SceneMeta, edit: impl FnOnce(&mut SceneMeta)) -> Option<StoryEvent> {
    let mut meta = before.clone();
    edit(&mut meta);
    (meta != *before).then(|| StoryEvent::SceneMeta(Box::new(meta)))
}

/// Show the selection, including its heading when it fits. A distant row
/// may have no measured height yet, especially just after a filter change.
/// In that case scroll straight to its index instead of estimating a distance.
fn show_row(list: &ListState, row: usize, heading: bool) {
    let first = if heading { row.saturating_sub(1) } else { row };
    if list.bounds_for_item(row).is_none() {
        list.scroll_to(ListOffset { item_ix: first, offset_in_item: px(0.) });
    } else {
        if heading {
            list.scroll_to_reveal_item(first);
        }
        list.scroll_to_reveal_item(row);
    }
}
