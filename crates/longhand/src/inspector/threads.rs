//! The document form's Threads field: thread chips (opening or removing each),
//! "Add…" picker (creating a thread if needed), plus inherited and
//! event-derived threads.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{Colors, Inspector, InspectorEvent, DocumentInfo, Subject, field_with_tooltip};
use crate::binder::BinderRef;
use crate::create::What;
use crate::picker::{Picked, Picker, PickerItem};

impl Inspector {
    fn set_threads(&mut self, threads: Vec<Slug>, cx: &mut Context<Self>) {
        self.apply(|meta| meta.threads = threads, cx);
    }

    fn add_thread(&mut self, id: Slug, origin: Option<EntityId>, cx: &mut Context<Self>) {
        self.apply_from(origin, |meta| meta.threads.push(id), cx);
    }

    /// Ask for a thread to add to the document: the threads it isn't in yet.
    fn pick_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Document(info) = &self.subject else { return };
        let available: Vec<(Slug, String)> =
            info.threads.iter().filter(|(id, _)| !info.meta.threads.contains(id)).cloned().collect();
        let items = available.iter().map(|(id, title)| PickerItem::new(title.clone()).detail(id.to_string())).collect();
        self.ask_for_thread("Add the scene to a thread…", available, items, None, window, cx);
    }

    /// Ask for a thread to add the document to or take it out of, for the
    /// outline, which has no list to take one off.
    pub(crate) fn pick_threads(&mut self, origin: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Document(info) = &self.subject else { return };
        let detail = |id: &Slug| if info.meta.threads.contains(id) { "in it: take it out" } else { "add it" };
        let items = info.threads.iter().map(|(id, title)| PickerItem::new(title.clone()).detail(detail(id))).collect();
        self.ask_for_thread("The scene's threads…", info.threads.clone(), items, Some(origin), window, cx);
    }

    fn ask_for_thread(
        &mut self,
        ask: &'static str,
        available: Vec<(Slug, String)>,
        items: Vec<PickerItem>,
        origin: Option<EntityId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let this = cx.entity().downgrade();
        let Some(scene) = self.document_meta().map(|meta| meta.id.clone()) else { return };
        Picker::open_or_create(
            ask,
            items,
            "New thread",
            move |picked, _, cx| {
                let asked = this.update(cx, |this, cx| {
                    if this.document_meta().map(|meta| &meta.id) != Some(&scene) { return }
                    match picked {
                        Picked::Item(ix) => {
                            let Some((id, _)) = available.get(ix).cloned() else { return };
                            this.apply_from(origin, |meta| {
                                if meta.threads.contains(&id) {
                                    meta.threads.retain(|t| t != &id);
                                } else {
                                    meta.threads.push(id);
                                }
                            }, cx);
                        }
                        Picked::New(title) => this.create(What::Thread, title, move |form, id, cx| form.add_thread(id, origin, cx), cx),
                    }
                });
                asked.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// The form's Threads field: a chip per thread (opens it, or removes
    /// it), "Add…", and the threads its events put it in.
    pub(super) fn render_threads_field(&mut self, info: &DocumentInfo, c: Colors, cx: &mut Context<Self>) -> Div {
        let name = |id: &Slug| info.threads.iter().find(|(t, _)| t == id).map(|(_, title)| title.clone());
        let chips = info.meta.threads.iter().enumerate().map(|(n, id)| {
            let (label, found) = match name(id) {
                Some(title) => (title, true),
                None => (format!("{id} (missing)"), false),
            };
            let (open, remove) = (id.clone(), id.clone());
            h_flex()
                .debug_selector({
                    let id = id.clone();
                    move || format!("scene-thread-{id}")
                })
                .gap_0p5()
                .pl_1()
                .rounded(px(4.))
                .border_1()
                .border_color(c.bar_track)
                .child(
                    Button::new(SharedString::from(format!("inspector-thread-{n}")))
                        .ghost()
                        .xsmall()
                        .label(label)
                        .when(!found, |this| this.text_color(c.danger))
                        .tooltip("Open the thread")
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            cx.emit(InspectorEvent::Open(BinderRef::Thread(open.clone())))
                        })),
                )
                .child(
                    div().debug_selector(move || format!("scene-thread-remove-{n}")).child(
                        Button::new(SharedString::from(format!("inspector-thread-remove-{n}")))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip("Remove from thread")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                let Some(mut threads) = this.document_meta().map(|m| m.threads.clone()) else { return };
                                threads.retain(|t| t != &remove);
                                this.set_threads(threads, cx);
                            })),
                    ),
                )
        });
        let add = div().debug_selector(|| "scene-thread-add".into()).child(
            Button::new("inspector-thread-add")
                .ghost()
                .xsmall()
                .icon(IconName::Plus)
                .label("Add…")
                .tooltip("Add to a thread, or make one")
                .on_click(cx.listener(|this, _, window, cx| this.pick_thread(window, cx))),
        );
        let inherited: Vec<String> =
            info.inherited_threads.iter().map(|id| name(id).unwrap_or_else(|| id.to_string())).collect();
        let through_events: Vec<String> =
            info.event_threads.iter().map(|id| name(id).unwrap_or_else(|| id.to_string())).collect();
        let control = v_flex()
            .gap_0p5()
            .child(h_flex().flex_wrap().gap_1().children(chips).child(add))
            .when(!inherited.is_empty(), |this| {
                this.child(div().text_xs().text_color(c.muted).child(format!("Inherited · {}", inherited.join(", "))))
            })
            .when(!through_events.is_empty(), |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(c.muted)
                        .child(format!("From events · {}", through_events.join(", "))),
                )
            });
        field_with_tooltip(
            "Threads",
            Some("Track a plotline across scenes. This scene also inherits threads from its folders."),
            control,
            None,
            c,
        )
    }
}
