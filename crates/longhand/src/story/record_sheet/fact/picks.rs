//! What a fact's form asks for with a picker: a character to add, where a
//! change happens (start, scene, event, or calendar date), who it was learned
//! from, which Fact Group it belongs to, and which Codex entries it is about.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::records::{Anchor, Change, CharacterStates, KnowledgeState, READER};

use super::super::{RecordSheet, Target};
use crate::create::What;
use crate::picker::{Picked, Picker, PickerItem};
use crate::sheet::{Choice, choice_state, form_row_required};
use crate::story::StoryEvent;

impl RecordSheet {
    /// Choose or change this fact's Fact Group (or create a new one).
    pub(in crate::story::record_sheet) fn pick_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(fact_id) = self.fact().map(|f| f.record.id.clone()) else { return };
        let mut options: Vec<Option<Slug>> = vec![None];
        let mut items = vec![PickerItem::new("None (ungrouped)").detail("Top-level fact")];
        for g in &self.lookup.fact_groups {
            options.push(Some(g.id.clone()));
            items.push(PickerItem::new(g.name.clone()).detail(g.detail.clone()));
        }
        let new_ix = options.len();
        items.push(PickerItem::new("New fact group…").detail("Create a group and move this fact into it"));
        let this = cx.entity().downgrade();
        Picker::open(
            "Fact group…",
            items,
            move |picked, _, cx| {
                this.update(cx, |sheet, cx| {
                    if picked == new_ix {
                        cx.emit(StoryEvent::NewFactGroupForFact(fact_id.clone()));
                    } else if let Some(group) = options.get(picked).cloned() {
                        sheet.set_fact_group(group, cx);
                    }
                })
                .ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Link a Codex entry this fact is about (`Fact.subjects`).
    pub(in crate::story::record_sheet) fn pick_subject(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.fact() else { return };
        let present = form.record.subjects.clone();
        let candidates: Vec<Slug> = self
            .lookup
            .list(Target::Entity)
            .iter()
            .filter(|n| !present.contains(&n.id))
            .map(|n| n.id.clone())
            .collect();
        let items: Vec<PickerItem> = self
            .lookup
            .list(Target::Entity)
            .iter()
            .filter(|n| !present.contains(&n.id))
            .map(|n| PickerItem::new(n.name.clone()).detail(n.detail.clone()))
            .collect();
        let this = cx.entity().downgrade();
        let (what, create) = self.lookup.types.new_entry(None);
        Picker::open_or_create(
            "Link a Codex entry…",
            items,
            create,
            move |picked, _window, cx| {
                this.update(cx, |sheet, cx| match picked {
                    Picked::Item(ix) => {
                        if let Some(id) = candidates.get(ix).cloned() {
                            sheet.add_fact_subject(id, cx);
                        }
                    }
                    Picked::New(name) => {
                        let add = |sheet: &mut Self, id: Slug, _: &mut Window, cx: &mut Context<Self>| {
                            sheet.add_fact_subject(id, cx);
                        };
                        sheet.create(what, name, add, cx);
                    }
                })
                .ok(); // gone with its window
            },
            window,
            cx,
        );
    }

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

    /// Ask where a change happens: from the start, on a date, at a scene, or at an event.
    pub(in crate::story::record_sheet) fn pick_anchor(
        &mut self,
        p: usize,
        c: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        enum ChoiceKind {
            Anchor(Anchor),
            DateDialog,
        }
        let mut choices = vec![ChoiceKind::Anchor(Anchor::Start), ChoiceKind::DateDialog];
        let mut items = vec![
            PickerItem::new("From the start").detail("Before the first scene"),
            PickerItem::new("On a calendar date…").detail("Enter a date in any project calendar"),
        ];
        for scene in self.lookup.list(Target::Scene) {
            choices.push(ChoiceKind::Anchor(Anchor::Scene(scene.id.clone())));
            items.push(PickerItem::new(scene.name.clone()).detail(format!("Scene · {}", scene.detail)));
        }
        for event in self.lookup.list(Target::Event) {
            choices.push(ChoiceKind::Anchor(Anchor::Event(event.id.clone())));
            items.push(PickerItem::new(event.name.clone()).detail(format!("Event · {}", event.detail)));
        }
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            "Where does it change? Start, date, scene or event…",
            items,
            "New event",
            move |picked, window, cx| {
                let chosen = this.update(cx, |sheet, cx| match picked {
                    Picked::Item(picked) => match choices.get(picked) {
                        Some(ChoiceKind::Anchor(anchor)) => {
                            let anchor = anchor.clone();
                            sheet.edit_change(p, c, cx, |change| change.set_anchor(anchor));
                        }
                        Some(ChoiceKind::DateDialog) => sheet.prompt_change_date(p, c, window, cx),
                        None => {}
                    },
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

    fn prompt_change_date(&self, p: usize, c: usize, window: &mut Window, cx: &mut Context<Self>) {
        let existing = self
            .fact()
            .and_then(|f| f.record.states.get(p)?.changes.get(c))
            .and_then(|ch| match ch.anchor() {
                Some(Anchor::Date { at, calendar }) => Some((at, calendar)),
                _ => None,
            });
        let (init_date, init_cal) = existing.unwrap_or((String::new(), None));
        let date_input = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. 1420-03-15").default_value(init_date));
        let cal_choices: Vec<Choice> = self
            .lookup
            .calendars()
            .iter()
            .map(|(id, cal)| Choice::new(cal.name.clone(), Some(id.to_string())))
            .collect();
        let default_cal_id = self.lookup.calendars().default_id().clone();
        let selected_cal = init_cal.map_or_else(|| default_cal_id.to_string(), |c| c.to_string());
        let cal_select = choice_state(cal_choices, Some(selected_cal), window, cx);
        let error: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(None));
        let focus_once = Rc::new(std::cell::Cell::new(true));
        let this = cx.entity().downgrade();

        window.open_dialog(cx, move |dialog, window, cx| {
            if focus_once.replace(false) {
                date_input.read(cx).focus_handle(cx).focus(window, cx);
            }
            let danger = cx.theme().danger;
            let err_msg = error.borrow().clone();
            let (dt_ok, cl_ok, err_ok, this_ok, def_cal_ok) =
                (date_input.clone(), cal_select.clone(), error.clone(), this.clone(), default_cal_id.clone());
            dialog
                .title("Date of knowledge change")
                .w(px(440.))
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            form_row_required("Date", cx).child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1p5()
                                    .child(div().flex_1().min_w_0().child(Input::new(&date_input).small()))
                                    .child(div().w(px(150.)).child(Select::new(&cal_select).small())),
                            ),
                        )
                        .when_some(err_msg, |el, msg| el.child(div().text_xs().text_color(danger).child(msg))),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("fact-date-ok").primary().label("Set date"))),
                )
                .on_ok(move |_, window, cx| {
                    let at = dt_ok.read(cx).value().trim().to_owned();
                    if at.is_empty() {
                        *err_ok.borrow_mut() = Some("Enter a date.".into());
                        return false;
                    }
                    let calendar = cl_ok
                        .read(cx)
                        .selected_value()
                        .and_then(Option::as_deref)
                        .and_then(|s| Slug::new(s).ok())
                        .filter(|c| *c != def_cal_ok);
                    this_ok
                        .update(cx, |sheet, cx| {
                            sheet.edit_change(p, c, cx, |change| change.set_anchor(Anchor::Date { at, calendar }));
                        })
                        .ok(); // gone with its window
                    window.close_dialog(cx);
                    false
                })
        });
    }

    /// Ask which entity a change's source is, and write its id.
    pub(in crate::story::record_sheet) fn pick_source(
        &mut self,
        p: usize,
        c: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
