//! Right-click context menus for corkboard document and folder cards,
//! plus inline popover menus for clicking Status, POV and
//! Thread chips directly on a card.

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::DocumentStatus;

use super::Corkboard;
use crate::binder::BinderRef;
use crate::inspector::STATUSES;
use crate::manuscript::ItemRef;
use crate::manuscript::model::{DocumentRow, SectionRow, ThreadMark};
use crate::story::StoryEvent;

/// Snapshot of corkboard data needed to build a document's context menu without
/// holding a borrow on `App` while `PopupMenu::submenu` mutates `cx`.
pub(super) struct DocumentMenuData {
    targets: Vec<Slug>,
    pov_choices: Vec<(Slug, String)>,
    all_threads: Vec<ThreadMark>,
    folders: Vec<(Slug, String)>,
    section_pos: Option<usize>,
    show_in_folder: bool,
}

impl Corkboard {
    pub(super) fn document_menu_data(&self, scene: &DocumentRow) -> DocumentMenuData {
        let id = scene.id();
        let section_pos = scene
            .section
            .as_ref()
            .and_then(|sec| self.documents_of(sec).position(|other| other == id));
        DocumentMenuData {
            targets: self.target_scenes(id),
            pov_choices: self.manuscript.pov_choices.clone(),
            all_threads: self.manuscript.all_threads.clone(),
            folders: self.manuscript.destination_folders.clone(),
            section_pos,
            show_in_folder: self.can_show_in_folder(&ItemRef::Document(id.clone())),
        }
    }

    /// Context menu when right-clicking a document card (handles single or multi-select).
    pub(super) fn build_document_context_menu(
        data: DocumentMenuData,
        scene: &DocumentRow,
        mut menu: PopupMenu,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
        board: WeakEntity<Self>,
    ) -> PopupMenu {
        let id = scene.id().clone();
        let DocumentMenuData { targets, pov_choices, all_threads, folders, section_pos, show_in_folder } = data;
        let multi = targets.len() > 1;
        let current_status = scene.meta.status;
        let current_pov = scene.meta.pov.clone();
        let own_threads = scene.meta.threads.clone();
        let current_section = scene.section.clone();

        if multi {
            menu = menu.label(format!("{} scenes selected", targets.len()));
        } else {
            let b = board.clone();
            let open_id = id.clone();
            menu = menu.item(
                PopupMenuItem::new("Open scene").icon(IconName::FileText).on_click(move |_, _, cx| {
                    b.update(cx, |_, cx| cx.emit(StoryEvent::Open(BinderRef::Document(open_id.clone())))).ok();
                }),
            );
            let b = board.clone();
            let side_id = id.clone();
            menu = menu.item(
                PopupMenuItem::new("Open to the side").icon(IconName::Columns2).on_click(move |_, _, cx| {
                    b.update(cx, |_, cx| cx.emit(StoryEvent::OpenToSide(BinderRef::Document(side_id.clone())))).ok();
                }),
            );
            if show_in_folder {
                menu = menu.item(folder_action(board.clone(), ItemRef::Document(id.clone())));
            }
            menu = menu.separator();
            let b = board.clone();
            let t_id = id.clone();
            menu = menu.item(
                PopupMenuItem::new("Edit title").icon(IconName::Pencil).on_click(move |_, window, cx| {
                    b.update(cx, |this, cx| {
                        this.select(Some(ItemRef::Document(t_id.clone())), cx);
                        this.edit_title(window, cx);
                    })
                    .ok();
                }),
            );
            let b = board.clone();
            let s_id = id.clone();
            menu = menu.item(
                PopupMenuItem::new("Edit synopsis").icon(IconName::SquarePen).on_click(move |_, window, cx| {
                    b.update(cx, |this, cx| {
                        this.select(Some(ItemRef::Document(s_id.clone())), cx);
                        this.edit_synopsis(window, cx);
                    })
                    .ok();
                }),
            );
        }

        menu = menu.separator();
        let b = board.clone();
        let status_targets = targets.clone();
        menu = menu.submenu("Set status", window, cx, move |menu, _, _| {
            build_status_menu(menu, &status_targets, (!multi).then_some(current_status), b.clone())
        });

        let b = board.clone();
        let pov_targets = targets.clone();
        menu = menu.submenu("Set POV", window, cx, move |menu, _, _| {
            build_pov_menu(menu, &pov_targets, &pov_choices, (!multi).then_some(current_pov.as_ref()).flatten(), b.clone())
        });

        if !all_threads.is_empty() {
            let b = board.clone();
            let thread_targets = targets.clone();
            menu = menu.submenu("Threads", window, cx, move |menu, _, _| {
                build_threads_menu(menu, &thread_targets, &all_threads, &own_threads, b.clone())
            });
        }

        if !multi {
            if let (Some(sec), Some(pos)) = (current_section.clone(), section_pos) {
                menu = menu.separator();
                let (b1, s1) = (board.clone(), sec.clone());
                menu = menu.item(
                    PopupMenuItem::new("Insert scene before").icon(IconName::Plus).on_click(move |_, _, cx| {
                        b1.update(cx, |_, cx| cx.emit(StoryEvent::InsertDocument { section: s1.clone(), at: pos })).ok();
                    }),
                );
                let (b2, s2) = (board.clone(), sec);
                menu = menu.item(
                    PopupMenuItem::new("Insert scene after").icon(IconName::Plus).on_click(move |_, _, cx| {
                        b2.update(cx, |_, cx| cx.emit(StoryEvent::InsertDocument { section: s2.clone(), at: pos + 1 }))
                            .ok();
                    }),
                );
            }
            let b = board.clone();
            let dup_id = id.clone();
            menu = menu.item(
                PopupMenuItem::new("Duplicate scene").icon(IconName::Copy).on_click(move |_, _, cx| {
                    b.update(cx, |_, cx| cx.emit(StoryEvent::DuplicateDocument(dup_id.clone()))).ok();
                }),
            );
        }

        if !folders.is_empty() {
            let b = board.clone();
            let move_targets = targets.clone();
            let cur = current_section;
            menu = menu.submenu("Move to chapter", window, cx, move |mut sub, _, _| {
                for (sec_id, title) in &folders {
                    let b = b.clone();
                    let move_targets = move_targets.clone();
                    let dest = sec_id.clone();
                    let here = !multi && cur.as_ref() == Some(sec_id);
                    sub = sub.item(
                        PopupMenuItem::new(title.clone()).checked(here).disabled(here).on_click(move |_, _, cx| {
                            b.update(cx, |this, cx| {
                                let at = this.documents_of(&dest).filter(|s| !move_targets.contains(s)).count();
                                if move_targets.len() == 1 {
                                    if let Some(first) = move_targets.first() {
                                        cx.emit(StoryEvent::PlaceDocument {
                                            scene: first.clone(),
                                            section: dest.clone(),
                                            at,
                                        });
                                    }
                                } else {
                                    cx.emit(StoryEvent::PlaceDocuments {
                                        scenes: move_targets.clone(),
                                        section: dest.clone(),
                                        at,
                                    });
                                }
                            })
                            .ok();
                        }),
                    );
                }
                sub
            });
        }

        menu = menu.separator();
        if !multi {
            let b = board;
            let del_id = id;
            menu = menu.item(
                PopupMenuItem::new("Delete").icon(IconName::Trash).danger().on_click(move |_, _, cx| {
                    b.update(cx, |_, cx| cx.emit(StoryEvent::DeleteItem(BinderRef::Document(del_id.clone())))).ok();
                }),
            );
        } else {
            let b = board;
            menu = menu.item(
                PopupMenuItem::new("Clear selection").on_click(move |_, _, cx| {
                    b.update(cx, |this, cx| {
                        this.selected_documents.clear();
                        cx.notify();
                    })
                    .ok();
                }),
            );
        }
        menu
    }

    /// Context menu when right-clicking a folder card.
    pub(super) fn section_context_menu(
        &self,
        section: &SectionRow,
        mut menu: PopupMenu,
        board: WeakEntity<Self>,
    ) -> PopupMenu {
        let id = section.id.clone();

        let (b, d_id) = (board.clone(), id.clone());
        menu = menu.item(
            PopupMenuItem::new(format!("Open {}", section.title))
                .icon(IconName::ArrowRight)
                .on_click(move |_, _, cx| {
                    b.update(cx, |this, cx| this.drill_into(&d_id, cx)).ok();
                }),
        );
        let (b, r_id) = (board.clone(), id.clone());
        menu = menu.item(
            PopupMenuItem::new("Open in Draft").icon(IconName::BookOpen).on_click(move |_, _, cx| {
                b.update(cx, |_, cx| cx.emit(StoryEvent::Open(BinderRef::Section(r_id.clone())))).ok();
            }),
        );
        let (b, s_id) = (board.clone(), id.clone());
        menu = menu.item(
            PopupMenuItem::new("Open to the side").icon(IconName::Columns2).on_click(move |_, _, cx| {
                b.update(cx, |_, cx| cx.emit(StoryEvent::OpenToSide(BinderRef::Section(s_id.clone())))).ok();
            }),
        );
        let item = ItemRef::Section(id.clone());
        if self.can_show_in_folder(&item) {
            menu = menu.item(folder_action(board.clone(), item));
        }
        menu = menu.separator();

        let (b, t_id) = (board.clone(), id.clone());
        menu = menu.item(
            PopupMenuItem::new("Edit title").icon(IconName::Pencil).on_click(move |_, window, cx| {
                b.update(cx, |this, cx| {
                    this.select(Some(ItemRef::Section(t_id.clone())), cx);
                    this.edit_title(window, cx);
                })
                .ok();
            }),
        );
        let (b, syn_id) = (board.clone(), id.clone());
        menu = menu.item(
            PopupMenuItem::new("Edit synopsis").icon(IconName::SquarePen).on_click(move |_, window, cx| {
                b.update(cx, |this, cx| {
                    this.select(Some(ItemRef::Section(syn_id.clone())), cx);
                    this.edit_synopsis(window, cx);
                })
                .ok();
            }),
        );

        menu = menu.separator();
        for (name, kind) in [("New document…", "document"), ("New folder…", "folder")] {
            let (board, parent) = (board.clone(), id.clone());
            let level = Slug::new(kind).expect("built-in item kinds are valid slugs");
            menu = menu.item(PopupMenuItem::new(name).icon(IconName::Plus).on_click(move |_, _, cx| {
                board.update(cx, |_, cx| {
                    cx.emit(StoryEvent::AddItem { parent: Some(parent.clone()), level: level.clone() });
                }).ok();
            }));
        }

        menu = menu.separator();
        menu.item(
            PopupMenuItem::new("Delete").icon(IconName::Trash).danger().on_click(move |_, _, cx| {
                board.update(cx, |_, cx| cx.emit(StoryEvent::DeleteItem(BinderRef::Section(id.clone())))).ok();
            }),
        )
    }
}

fn folder_action(board: WeakEntity<Corkboard>, item: ItemRef) -> PopupMenuItem {
    PopupMenuItem::new("Show in folder").icon(IconName::Folder).on_click(move |_, _, cx| {
        board.update(cx, |this, cx| this.show_in_folder(&item, cx)).ok(); // closed board
    })
}

pub(super) fn build_status_menu(
    mut menu: PopupMenu,
    targets: &[Slug],
    current: Option<DocumentStatus>,
    board: WeakEntity<Corkboard>,
) -> PopupMenu {
    for status in STATUSES {
        let b = board.clone();
        let targets = targets.to_vec();
        menu = menu.item(
            PopupMenuItem::new(status.label()).checked(current == Some(status)).on_click(move |_, _, cx| {
                b.update(cx, |this, cx| this.apply_status(&targets, status, cx)).ok();
            }),
        );
    }
    menu
}

pub(super) fn build_pov_menu(
    mut menu: PopupMenu,
    targets: &[Slug],
    choices: &[(Slug, String)],
    current: Option<&Slug>,
    board: WeakEntity<Corkboard>,
) -> PopupMenu {
    let b = board.clone();
    let none_targets = targets.to_vec();
    menu = menu.item(PopupMenuItem::new("None").checked(current.is_none()).on_click(move |_, _, cx| {
        b.update(cx, |this, cx| this.apply_pov(&none_targets, None, cx)).ok();
    }));
    if !choices.is_empty() {
        menu = menu.separator();
    }
    for (id, name) in choices {
        let b = board.clone();
        let targets = targets.to_vec();
        let pov = id.clone();
        menu = menu.item(
            PopupMenuItem::new(name.clone()).checked(current == Some(id)).on_click(move |_, _, cx| {
                b.update(cx, |this, cx| this.apply_pov(&targets, Some(pov.clone()), cx)).ok();
            }),
        );
    }
    menu
}

pub(super) fn build_threads_menu(
    mut menu: PopupMenu,
    targets: &[Slug],
    all_threads: &[ThreadMark],
    active: &[Slug],
    board: WeakEntity<Corkboard>,
) -> PopupMenu {
    for thread in all_threads {
        let b = board.clone();
        let targets = targets.to_vec();
        let tid = thread.id.clone();
        menu = menu.item(
            PopupMenuItem::new(thread.title.clone()).checked(active.contains(&thread.id)).on_click(
                move |_, _, cx| {
                    b.update(cx, |this, cx| this.toggle_thread(&targets, &tid, cx)).ok();
                },
            ),
        );
    }
    menu
}
