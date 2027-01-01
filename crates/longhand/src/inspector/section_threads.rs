//! Section-level thread tagging in the inspector: editable thread chips on
//! container sections (Parts, Chapters, Acts, etc.) plus inherited threads from
//! ancestor sections.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{Colors, Inspector, InspectorEvent, Subject, field_with_tooltip};
use crate::binder::BinderRef;
use crate::create::What;
use crate::picker::{Picked, Picker, PickerItem};

#[derive(Clone)]
pub struct SectionInfo {
    pub id: Slug,
    pub item: Option<Box<longhand_core::project::ItemSettings>>,
    pub level: String,
    pub words: usize,
    pub synopsis: String,
    /// Optional author override for this folder and its descendants.
    pub author: Option<String>,
    /// Inherited author from ancestor folders, manuscript byline, or project author.
    pub inherited_author: String,
    /// Threads tagged directly on this section.
    pub threads: Vec<Slug>,
    /// Threads inherited from ancestor sections.
    pub inherited_threads: Vec<Slug>,
    /// Every thread in the project, `(id, title)`, for the picker.
    pub all_threads: Vec<(Slug, String)>,
}

impl Inspector {
    fn set_section_threads(&mut self, section: Slug, threads: Vec<Slug>, cx: &mut Context<Self>) {
        if let Subject::Section(info) = &mut self.subject
            && info.id == section
        {
            info.threads.clone_from(&threads);
            cx.notify();
        }
        cx.emit(InspectorEvent::SectionThreadsChanged { section, threads });
    }

    fn add_section_thread(&mut self, id: Slug, cx: &mut Context<Self>) {
        let Subject::Section(info) = &self.subject else { return };
        let section = info.id.clone();
        let mut threads = info.threads.clone();
        if !threads.contains(&id) {
            threads.push(id);
            self.set_section_threads(section, threads, cx);
        }
    }

    fn pick_section_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Section(info) = &self.subject else { return };
        let available: Vec<(Slug, String)> =
            info.all_threads.iter().filter(|(id, _)| !info.threads.contains(id)).cloned().collect();
        let items = available.iter().map(|(id, title)| PickerItem::new(title.clone()).detail(id.to_string())).collect();
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            "Add the section to a thread…",
            items,
            "New thread",
            move |picked, _, cx| {
                this.update(cx, |this, cx| match picked {
                    Picked::Item(ix) => {
                        if let Some((id, _)) = available.get(ix).cloned() {
                            this.add_section_thread(id, cx);
                        }
                    }
                    Picked::New(title) => this.create(What::Thread, title, Self::add_section_thread, cx),
                })
                .ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Editable thread tags on a container section (Act, Part, Chapter, etc.).
    pub(super) fn render_section_threads_field(
        &mut self,
        info: &SectionInfo,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = |id: &Slug| info.all_threads.iter().find(|(t, _)| t == id).map(|(_, title)| title.clone());
        let sec_id = info.id.clone();
        let chips = info.threads.iter().enumerate().map(|(n, id)| {
            let (label, found) = match name(id) {
                Some(title) => (title, true),
                None => (format!("{id} (missing)"), false),
            };
            let (open, remove, sec) = (id.clone(), id.clone(), sec_id.clone());
            h_flex()
                .gap_0p5()
                .pl_1()
                .rounded(px(4.))
                .border_1()
                .border_color(c.bar_track)
                .child(
                    Button::new(SharedString::from(format!("inspector-sec-thread-{n}")))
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
                    Button::new(SharedString::from(format!("inspector-sec-thread-remove-{n}")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tooltip("Remove from thread")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            let Subject::Section(info) = &this.subject else { return };
                            let mut threads = info.threads.clone();
                            threads.retain(|t| t != &remove);
                            this.set_section_threads(sec.clone(), threads, cx);
                        })),
                )
        });
        let add = Button::new("inspector-sec-thread-add")
            .debug_selector(|| "section-thread-add".into())
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .label("Add…")
            .tooltip("Tag this section (and its scenes) with a thread")
            .on_click(cx.listener(|this, _, window, cx| this.pick_section_thread(window, cx)));
        let inherited: Vec<String> =
            info.inherited_threads.iter().map(|id| name(id).unwrap_or_else(|| id.to_string())).collect();
        let control = v_flex().gap_0p5().child(h_flex().flex_wrap().gap_1().children(chips).child(add)).when(
            !inherited.is_empty(),
            |this| {
                this.child(div().text_xs().text_color(c.muted).child(format!("Inherited · {}", inherited.join(", "))))
            },
        );
        field_with_tooltip(
            "Threads",
            Some("Add a thread here to track a plotline in every scene in this folder and its subfolders."),
            control,
            None,
            c,
        )
    }
}
