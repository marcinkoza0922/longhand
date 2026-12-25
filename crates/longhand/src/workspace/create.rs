//! Making things without leaving what is open: what a picker's "New …" row
//! asks for ([`Create`]), names in the prose added to the Codex, and the
//! picker of entry types, which puts the type used last first.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::{Event, Thread};

use super::Workspace;
use crate::binder::BinderRef;
use crate::create::{Create, What};
use crate::picker::{Picked, Picker, PickerItem};

/// Calendars are Codex documents, but never entity types.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Choices {
    Codex,
    Entities,
}

impl Workspace {
    /// Make what a form's picker or the editor asked for and give it the id.
    pub(super) fn create_for(&mut self, create: &Create, window: &mut Window, cx: &mut Context<Self>) {
        let create = create.clone();
        let name = create.name.trim();
        let (made, said) = match &create.what {
            What::Entry(Some(kind)) if self.project.entity_type(kind).is_some() => {
                let kind = kind.clone();
                return self.create_entry(&kind, &create, window, cx);
            }
            What::Entry(_) => {
                let title = format!("Add “{name}” to the Codex as…");
                return self.pick_type(title, Choices::Entities, window, cx, move |this, kind, window, cx| {
                    this.create_entry(&kind, &create, window, cx);
                });
            }
            What::Thread => (self.project.create_record::<Thread>(name), "New thread"),
            What::Event => (self.project.create_record::<Event>(name), "New event"),
        };
        match made {
            Ok(id) => {
                let said = format!("{said}: “{name}”");
                if matches!(create.what, What::Event) {
                    self.codex_changed(cx);
                }
                self.refresh_sheet_targets(cx);
                self.story_changed(cx);
                self.schedule_commit(cx);
                self.report_info(said.into(), None, cx);
                self.hand_over(&create, id, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    fn create_entry(&mut self, kind: &Slug, create: &Create, window: &mut Window, cx: &mut Context<Self>) {
        let name = create.name.trim();
        match self.project.create_entity(kind, name) {
            Ok(id) => {
                let type_name = self.project.entity_type(kind).map_or_else(String::new, |ty| ty.name.to_lowercase());
                self.last_type = Some(kind.clone());
                self.codex_changed(cx);
                self.schedule_commit(cx);
                self.report_info(format!("New {type_name}: “{name}”").into(), None, cx);
                self.hand_over(create, id, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// Give a new item to whoever asked for it, once the workspace is free:
    /// a form answers with an event of its own.
    fn hand_over(&self, create: &Create, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let then = create.then.clone();
        window.defer(cx, move |window, cx| then(id, window, cx));
    }

    /// "Another name for…": add `name` to the entry's other names.
    pub(super) fn add_alias(&mut self, id: &Slug, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.save_now(cx);
        let Some(entity) = self.project.entity(id) else { return };
        let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
        let of = meta.name.clone();
        if !meta.aliases.iter().any(|alias| alias == name) {
            meta.aliases.push(name.to_owned());
        }
        if let Err(e) = self.project.save_entity(meta, &prose) {
            return self.report_error(e, cx);
        }
        // Its form has the other names as they were.
        if self.is_open(&BinderRef::Entity(id.clone())) {
            self.reopen(true, window, cx);
        }
        self.codex_changed(cx);
        self.schedule_commit(cx);
        self.report_info(format!("“{name}” is another name for {of}").into(), None, cx);
    }

    /// Pick one of the entry types, with parent types always above their
    /// subtypes (putting the last-used type's family first), or make one.
    pub(super) fn pick_type(
        &mut self,
        title: impl Into<SharedString>,
        choices: Choices,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, Slug, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let types = self.project.entity_types_in_tree_order(self.last_type.as_ref());
        let mut items: Vec<PickerItem> = types
            .iter()
            .map(|id| {
                let icon = crate::assets::type_icon(self.project.entity_type_effective_icon(id));
                PickerItem::new(self.project.entity_type_breadcrumb(id)).icon(icon)
            })
            .collect();
        if choices == Choices::Codex {
            items.push(
                PickerItem::new("Calendar")
                    .icon(assets::IconName::CalendarDays.path())
                    .detail("Add a real-world or fictional calendar"),
            );
        }
        let this = cx.entity().downgrade();
        let picker = Picker::open_or_create(
            title,
            items,
            "New type",
            move |picked, window, cx| {
                let picked = this.update(cx, |this, cx| {
                    let kind = match picked {
                        Picked::Item(ix) if choices == Choices::Codex && ix == types.len() => {
                            return this.new_calendar(window, cx);
                        }
                        Picked::Item(ix) => types.get(ix).cloned(),
                        Picked::New(name) => this.create_type(&name, cx),
                    };
                    if let Some(kind) = kind {
                        then(this, kind, window, cx);
                    }
                });
                picked.ok(); // gone with its window
            },
            window,
            cx,
        );
        if choices == Choices::Codex {
            self.offer_new_type(&picker, cx);
        }
    }

    /// Stack the prompt over the picker, keeping its query and highlighted
    /// row on cancel. Once the prompt closes, use the typed-name path.
    fn offer_new_type(&self, picker: &Entity<Picker>, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let list = picker.downgrade();
        picker.update(cx, |picker, _| {
            picker.set_create_prompt(move |query, window, cx| {
                let Some(ws) = this.upgrade() else { return };
                ws.update(cx, |ws, cx| ws.ask_type_name(list.clone(), query, window, cx));
            });
        });
    }

    fn ask_type_name(&mut self, list: WeakEntity<Picker>, query: String, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Singular name, such as Ship or Spell";
        self.prompt("New type", detail, query, "Create", move |_, name, window, cx| {
            if name.trim().is_empty() {
                return Err("Give the type a name.".into());
            }
            let list = list.clone();
            window.defer(cx, move |window, cx| {
                if let Some(list) = list.upgrade() {
                    list.update(cx, |picker, cx| picker.finish(Picked::New(name), false, window, cx));
                }
            });
            Ok(())
        }, window, cx);
    }

    fn create_type(&mut self, name: &str, cx: &mut Context<Self>) -> Option<Slug> {
        let parent = Slug::new("concept").expect("valid built-in slug");
        match self.project.create_entity_subtype(&parent, name) {
            Ok(id) => {
                self.codex_changed(cx);
                self.schedule_commit(cx);
                Some(id)
            }
            Err(e) => {
                self.report_error(e, cx);
                None
            }
        }
    }
}
