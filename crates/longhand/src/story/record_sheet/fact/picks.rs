//! What a fact's form asks for with a picker: a character to add, where a
//! change happens, and who it was learned from. Each can be made there.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::records::{Anchor, Change, CharacterStates, KnowledgeState, READER};

use super::super::{RecordSheet, Target};
use crate::create::What;
use crate::picker::{Picked, Picker, PickerItem};

impl RecordSheet {
    /// Ask for a character (or the reader) to add, with one change:
    /// unaware from the start.
    pub(in crate::story::record_sheet) fn pick_character(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.fact() else { return };
        let present: Vec<&str> = form.record.states.iter().map(|s| s.who.as_str()).collect();
        let mut whos = Vec::new();
        let mut items = Vec::new();
        if !present.contains(&READER) {
            whos.push(READER.to_owned());
            items.push(PickerItem::new("The reader").detail("For dramatic irony"));
        }
        for named in self.lookup.list(Target::Entity).iter().filter(|n| !present.contains(&n.id.as_str())) {
            whos.push(named.id.to_string());
            items.push(PickerItem::new(named.name.clone()).detail(named.detail.clone()));
        }
        let this = cx.entity().downgrade();
        let (what, create) = self.lookup.types.new_entry(Some("character"));
        Picker::open_or_create(
            "Add a character…",
            items,
            create,
            move |picked, window, cx| {
                let added = this.update(cx, |sheet, cx| match picked {
                    Picked::Item(picked) => {
                        let Some(who) = whos.get(picked).cloned() else { return };
                        sheet.add_character(who, window, cx);
                    }
                    Picked::New(name) => {
                        let add = |sheet: &mut Self, id: Slug, window: &mut Window, cx: &mut Context<Self>| {
                            sheet.add_character(id.to_string(), window, cx);
                        };
                        sheet.create(what, name, add, cx);
                    }
                });
                added.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    fn add_character(&mut self, who: String, window: &mut Window, cx: &mut Context<Self>) {
        self.restructure(window, cx, |fact| {
            let changes = vec![Change::new(KnowledgeState::Unaware, Anchor::Start)];
            fact.states.push(CharacterStates { who, changes, extra: toml::Table::new() });
        });
    }

    /// Ask where a change happens: from the start, at a scene, at an event.
    pub(in crate::story::record_sheet) fn pick_anchor(&mut self, p: usize, c: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut anchors = vec![Anchor::Start];
        let mut items = vec![PickerItem::new("From the start").detail("Before the first scene")];
        for scene in self.lookup.list(Target::Scene) {
            anchors.push(Anchor::Scene(scene.id.clone()));
            items.push(PickerItem::new(scene.name.clone()).detail(format!("Scene · {}", scene.detail)));
        }
        for event in self.lookup.list(Target::Event) {
            anchors.push(Anchor::Event(event.id.clone()));
            items.push(PickerItem::new(event.name.clone()).detail(format!("Event · {}", event.detail)));
        }
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            "Where does it change? The start, a scene or an event…",
            items,
            "New event",
            move |picked, _, cx| {
                let chosen = this.update(cx, |sheet, cx| match picked {
                    Picked::Item(picked) => {
                        let Some(anchor) = anchors.get(picked).cloned() else { return };
                        sheet.edit_change(p, c, cx, |change| change.set_anchor(anchor));
                    }
                    Picked::New(title) => {
                        let at = move |sheet: &mut Self, id: Slug, _: &mut Window, cx: &mut Context<Self>| {
                            sheet.edit_change(p, c, cx, |change| change.set_anchor(Anchor::Event(id)));
                        };
                        sheet.create(What::Event, title, at, cx);
                    }
                });
                chosen.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Ask which entity a change's source is, and write its id.
    pub(in crate::story::record_sheet) fn pick_source(&mut self, p: usize, c: usize, window: &mut Window, cx: &mut Context<Self>) {
        let entities: Vec<Slug> = self.lookup.entities.iter().map(|e| e.id.clone()).collect();
        let items =
            self.lookup.entities.iter().map(|e| PickerItem::new(e.name.clone()).detail(e.detail.clone())).collect();
        let this = cx.entity().downgrade();
        let (what, create) = self.lookup.types.new_entry(Some("character"));
        Picker::open_or_create(
            "Learned it from…",
            items,
            create,
            move |picked, window, cx| {
                let set = move |sheet: &mut Self, id: Slug, window: &mut Window, cx: &mut Context<Self>| {
                    sheet.set_source(p, c, &id, window, cx);
                };
                let chosen = this.update(cx, |sheet, cx| match picked {
                    Picked::Item(picked) => {
                        let Some(id) = entities.get(picked).cloned() else { return };
                        set(sheet, id, window, cx);
                    }
                    Picked::New(name) => sheet.create(what, name, set, cx),
                });
                chosen.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    fn set_source(&mut self, p: usize, c: usize, id: &Slug, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.fact().and_then(|f| f.rows.get(p)?.get(c)) {
            row.source.update(cx, |input, cx| input.set_value(id.to_string(), window, cx));
        }
        self.edit_change(p, c, cx, |change| change.source = Some(id.to_string()));
    }
}
