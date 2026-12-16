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
                return self.pick_type(title, None, window, cx, move |this, kind, window, cx| {
                    this.create_entry(&kind, &create, window, cx);
                });
            }
            What::Thread => (self.project.create_record::<Thread>(name), "New thread"),
            What::Event => (self.project.create_record::<Event>(name), "New event"),
        };
        match made {
            Ok(id) => {
                let said = format!("{said}: “{name}”");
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
        match self.project.create_entity_in(kind, None, name) {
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

    /// Pick one of the entry types (but `except`), the one used last first;
    /// or make one.
    pub(super) fn pick_type(
        &mut self,
        title: impl Into<SharedString>,
        except: Option<&Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, Slug, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let mut types: Vec<_> = self.project.entity_types().filter(|(id, _)| Some(*id) != except).collect();
        types.sort_by_key(|(id, _)| Some(*id) != self.last_type.as_ref());
        let (types, items): (Vec<Slug>, Vec<PickerItem>) =
            types.into_iter().map(|(id, ty)| (id.clone(), PickerItem::new(ty.name.clone()))).unzip();
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            title,
            items,
            "New type",
            move |picked, window, cx| {
                let picked = this.update(cx, |this, cx| {
                    let kind = match picked {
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
    }

    fn create_type(&mut self, name: &str, cx: &mut Context<Self>) -> Option<Slug> {
        match self.project.create_entity_type(name) {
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
