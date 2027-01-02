//! Views of the manuscript root or a folder (`docs/design/ui/views/manuscript.md`).
//! Corkboard and Outline show cards and rows, Threads traces storylines
//! and Draft ([`reading`]) lets the writer edit consecutive documents.
//!
//! [`model`] works out what the first two show. Committed changes go to
//! the workspace via [`StoryEvent::DocumentMeta`], as in the inspector.

pub(crate) mod cards;
pub(crate) mod controls;
pub mod corkboard;
mod feedback;
pub(crate) mod dropdown;
pub mod model;
pub mod outline;
mod overview;
pub mod reading;

use gpui_kit::*;
use longhand_core::scene::DocumentMeta;
use longhand_core::{Project, Slug};

/// The folder header and command palette must predict the same picker.
pub(crate) fn single_scene_template(project: &Project, parent: &Slug) -> bool {
    let book = project.manuscript_of(parent).map(|section| &section.id);
    project.templates(longhand_core::templates::Kind::Scene, book).len() == 1
}

use self::corkboard::Corkboard;
use self::dropdown::Host as _;
use self::model::{Manuscript, Pending, Planning};
use self::outline::OutlineView;
use self::reading::ReadingView;
use crate::binder::{BinderRef, ManuscriptView};
use crate::story::StoryEvent;
use crate::story::thread_graph::ThreadGraph;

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
        ShowInFolder,
        /// Edit the selected card's synopsis, or the outline's selected cell.
        EditSelected,
        /// Edit the selected card's title inline on the corkboard.
        EditTitle,
        /// Leave a live card synopsis or cancel an outline cell draft.
        StopEditing,
        /// While reading: go to the next scene, or the previous.
        NextScene,
        PreviousScene,
        /// Sort the outline by the selected column, then the other way, then not at all.
        SortByColumn,
        /// Choose or remove one of the shared filters.
        FilterScenes,
        ClearFilters,
        ToggleUnplaced,
        ToggleCompactCards,
        /// Make corkboard cards larger or smaller (Compact / Medium / Large).
        CardSizeUp,
        CardSizeDown,
        /// Cycle card edge color coding on the corkboard.
        CycleColorBy,
        /// Switch between section rows and chapter columns on the corkboard.
        ToggleColumnsMode,
        /// Select all visible scene cards on the corkboard.
        SelectAllCards,
        /// Open Display. Keep the original action name for existing keymaps.
        ChooseCardDetails,
        ChooseColumns,
        ChooseContent,
        ColumnOptions,
        ToggleThreadLegend,
        /// Navigate up to the parent container level.
        GoToParent,
        /// Expand all lower levels in the current scope.
        ExpandAll,
        /// Collapse lower levels in the current scope.
        CollapseAll,
        /// Collapse or expand the selected folder in Outline.
        ToggleSectionCollapse,
    ]
);

/// One selectable/editable item inside Outline or Corkboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemRef {
    Document(Slug),
    Section(Slug),
}

impl ItemRef {
    pub fn to_binder(&self) -> BinderRef {
        match self {
            Self::Document(id) => BinderRef::Document(id.clone()),
            Self::Section(id) => BinderRef::Section(id.clone()),
        }
    }
}

/// One of the views, open.
#[derive(Clone)]
pub enum ManuscriptDoc {
    Corkboard(Entity<Corkboard>),
    Outline(Entity<OutlineView>),
    Threads(Entity<ThreadGraph>),
    /// The editable Draft for the whole manuscript or one folder.
    Reading(Entity<ReadingView>),
}

impl ManuscriptDoc {
    pub fn view(&self) -> ManuscriptView {
        match self {
            Self::Corkboard(_) => ManuscriptView::Corkboard,
            Self::Outline(_) => ManuscriptView::Outline,
            Self::Threads(_) => ManuscriptView::Threads,
            Self::Reading(_) => ManuscriptView::Reading,
        }
    }

    pub fn entity_id(&self) -> EntityId {
        match self {
            Self::Corkboard(v) => v.entity_id(),
            Self::Outline(v) => v.entity_id(),
            Self::Threads(v) => v.entity_id(),
            Self::Reading(v) => v.entity_id(),
        }
    }

    pub fn element(&self) -> AnyElement {
        match self {
            Self::Corkboard(v) => v.clone().into_any_element(),
            Self::Outline(v) => v.clone().into_any_element(),
            Self::Threads(v) => v.clone().into_any_element(),
            Self::Reading(v) => v.clone().into_any_element(),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |view, cx| view.dismiss(window, cx)),
            Self::Outline(v) => v.update(cx, |view, cx| view.dismiss(window, cx)),
            Self::Threads(v) => v.read(cx).focus_handle(cx).focus(window, cx),
            Self::Reading(v) => {
                if let Some(editor) = v.read(cx).active_editor() {
                    editor.update(cx, |ed, cx| ed.focus(window, cx));
                } else {
                    v.read(cx).focus_handle(cx).focus(window, cx);
                }
            }
        }
    }

    /// The selected document, folder, event or thread for the inspector and binder.
    pub fn selected(&self, cx: &App) -> Option<BinderRef> {
        match self {
            Self::Corkboard(v) => v.read(cx).selected_item(),
            Self::Outline(v) => v.read(cx).selected_item(),
            Self::Threads(v) => v.read(cx).selected(),
            Self::Reading(v) => v.read(cx).selected_document().cloned().map(BinderRef::Document),
        }
    }

    /// The selected document in a planning view. In Draft, use the active
    /// editor or the document at the top of the page.
    pub fn place(&self, cx: &App) -> Option<Slug> {
        match self {
            Self::Corkboard(v) => v.read(cx).selected().cloned(),
            Self::Outline(v) => v.read(cx).selected().cloned(),
            Self::Threads(v) => match v.read(cx).selected() {
                Some(BinderRef::Document(id)) => Some(id),
                _ => None,
            },
            Self::Reading(v) => v.read(cx).top_document().cloned(),
        }
    }

    /// Whether this view supports editing document metadata on cards or rows.
    pub fn is_corkboard_or_outline(&self) -> bool {
        match self {
            Self::Corkboard(_) | Self::Outline(_) => true,
            Self::Threads(_) | Self::Reading(_) => false,
        }
    }

    /// Carry the display preferences and selection across planning layouts.
    /// A board card can stand for a whole branch of the outline.
    pub fn follow(&self, previous: &Self, cx: &mut App) {
        match (previous, self) {
            (Self::Outline(outline), Self::Corkboard(board)) => {
                let outline = outline.read(cx);
                let overview = outline.overview.clone();
                let selected = outline.selection();
                board.update(cx, |board, cx| {
                    board.follow(overview, cx);
                    if let Some(item) = selected {
                        board.reveal_item(item.clone(), cx);
                        if board.selected_item() != Some(item.to_binder()) {
                            board.returning = Some(item);
                        }
                    }
                });
            }
            (Self::Corkboard(board), Self::Outline(outline)) => {
                let board = board.read(cx);
                let overview = board.overview.clone();
                let selected = board.returning.clone().or_else(|| board.selection());
                outline.update(cx, |outline, cx| {
                    outline.follow(overview, cx);
                    if let Some(item) = selected {
                        outline.reveal_item(item, cx);
                    }
                });
            }
            (Self::Outline(_) | Self::Corkboard(_) | Self::Reading(_) | Self::Threads(_), Self::Outline(_) | Self::Corkboard(_) | Self::Reading(_) | Self::Threads(_)) => {}
        }
    }

    pub fn finish_edits(&self, cx: &mut App) {
        match self {
            Self::Outline(v) => v.update(cx, |v, cx| v.finish(cx)),
            Self::Corkboard(v) => v.update(cx, |v, cx| v.finish(cx)),
            Self::Reading(_) | Self::Threads(_) => {}
        }
    }

    /// Bring a document into view.
    pub fn reveal(&self, document: &Slug, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.reveal(document, cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.reveal(document, cx)),
            Self::Threads(v) => v.update(cx, |v, cx| v.reveal_document(document, cx)),
            Self::Reading(v) => v.update(cx, |v, cx| v.reveal(document, cx)),
        }
    }

    /// Select a folder and bring it into view in Outline or Corkboard.
    pub fn reveal_section(&self, section: &Slug, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.reveal_section(section, cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.reveal_section(section, cx)),
            Self::Threads(_) | Self::Reading(_) => {}
        }
    }

    pub(crate) fn flash_item(&self, item: &ItemRef, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.flash_selected(item, cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.flash_selected(item, cx)),
            Self::Threads(_) | Self::Reading(_) => {}
        }
    }

    pub(crate) fn can_reflect_peer_metadata(&self, cx: &App) -> bool {
        match self {
            Self::Corkboard(v) => v.read(cx).can_reflect_peer_metadata(),
            Self::Outline(v) => v.read(cx).can_reflect_peer_metadata(),
            Self::Threads(_) | Self::Reading(_) => false,
        }
    }

    pub(crate) fn cue_metadata(&self, changes: crate::metadata_feedback::Changes, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.cue_metadata(changes, cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.cue_metadata(changes, cx)),
            Self::Threads(_) | Self::Reading(_) => {}
        }
    }

    pub fn shows(&self, document: &Slug, cx: &App) -> bool {
        match self {
            Self::Corkboard(v) => v.read(cx).shows(document),
            Self::Outline(v) => v.read(cx).shows(document),
            Self::Threads(_) | Self::Reading(_) => false,
        }
    }

    /// Edit a new item's synopsis on its card or its title in Outline.
    pub fn edit_new(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.edit_synopsis(window, cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.edit_title(window, cx)),
            Self::Threads(_) | Self::Reading(_) => {}
        }
    }

    /// Show the project as it is now, with the edits not written yet.
    pub fn project_changed(
        &self,
        project: &Project,
        pending: &Pending,
        planning: &Planning,
        target: &BinderRef,
        cx: &mut App,
    ) {
        let scope = if let BinderRef::Section(id) = target { Some(id) } else { None };
        let book = || Manuscript { planning: planning.clone(), ..Manuscript::in_section(project, pending, scope) };
        match self {
            Self::Corkboard(v) => v.update(cx, |v, cx| v.project_changed(book(), cx)),
            Self::Outline(v) => v.update(cx, |v, cx| v.project_changed(book(), cx)),
            Self::Threads(v) => v.update(cx, |v, cx| v.project_changed_scoped(project, scope, &planning.filters, pending, cx)),
            Self::Reading(v) => v.update(cx, |v, cx| v.project_changed(project, cx)),
        }
    }

    /// What it remembers between runs.
    pub fn view_state(&self, cx: &App) -> toml::Table {
        match self {
            Self::Corkboard(v) => v.read(cx).view_state(),
            Self::Reading(_) => toml::Table::new(),
            Self::Outline(v) => v.read(cx).view_state(),
            Self::Threads(v) => v.read(cx).view_state(),
        }
    }
}

/// Report a document metadata change from either planning view.
fn edited(before: &DocumentMeta, edit: impl FnOnce(&mut DocumentMeta)) -> Option<StoryEvent> {
    let mut meta = before.clone();
    edit(&mut meta);
    (meta != *before).then(|| StoryEvent::DocumentMeta(Box::new(meta)))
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
