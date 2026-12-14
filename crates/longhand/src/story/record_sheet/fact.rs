//! A fact's form: statement (in the header), truth, and for each character
//! (or the reader) their changes: the state, where it happens (from the
//! start, at a scene, at an event), what they believe instead, and where
//! they learned it.
//!
//! The rows' controls are made from the record; adding or removing a
//! character or a change makes them again.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::Fact;
use longhand_core::story::records::{Anchor, Change, CharacterStates, KnowledgeState, READER};

use super::{Form, RecordSheet, Target};
use crate::picker::{Picker, PickerItem};
use crate::sheet::{Choice, ChoiceState, choice_state, form_row};
use crate::story::colors::{state_color, state_icon};

pub struct FactForm {
    pub record: Fact,
    pub truth: Entity<ChoiceState>,
    /// The controls of each character's changes, as `record.states`.
    pub(super) rows: Vec<Vec<ChangeRow>>,
    _rows: Vec<Subscription>,
}

pub(super) struct ChangeRow {
    pub(super) state: Entity<ChoiceState>,
    pub(super) belief: Entity<InputState>,
    pub(super) source: Entity<InputState>,
}

/// Which text of a change a field edits.
#[derive(Clone, Copy)]
enum Text {
    Belief,
    Source,
}

impl FactForm {
    pub fn new(
        record: Fact,
        subscriptions: &mut Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<RecordSheet>,
    ) -> Self {
        let choices = vec![Choice::new("True", Some("true".into())), Choice::new("False", Some("false".into()))];
        let truth = choice_state(choices, Some(record.truth.to_string()), window, cx);
        subscriptions.push(cx.subscribe(&truth, |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
            let SelectEvent::Confirm(value) = event;
            let Some(truth) = value.clone().flatten().map(|v| v == "true") else { return };
            this.modify(cx, |form| {
                if let Form::Fact(f) = form {
                    f.record.truth = truth;
                }
            });
        }));
        let (rows, row_subscriptions) = build_rows(&record, window, cx);
        Self { record, truth, rows, _rows: row_subscriptions }
    }
}

/// Controls for every change of every character.
fn build_rows(
    record: &Fact,
    window: &mut Window,
    cx: &mut Context<RecordSheet>,
) -> (Vec<Vec<ChangeRow>>, Vec<Subscription>) {
    let mut subscriptions = Vec::new();
    let states =
        KnowledgeState::ALL.iter().map(|s| Choice::new(state_label(*s), Some(s.key().to_owned()))).collect::<Vec<_>>();
    let rows = (record.states.iter().enumerate())
        .map(|(p, person)| {
            (person.changes.iter().enumerate())
                .map(|(c, change)| {
                    let state = choice_state(states.clone(), Some(change.state.key().to_owned()), window, cx);
                    subscriptions.push(cx.subscribe(&state, move |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                        let SelectEvent::Confirm(value) = event;
                        let state = value
                            .clone()
                            .flatten()
                            .and_then(|v| KnowledgeState::ALL.into_iter().find(|s| s.key() == v));
                        if let Some(state) = state {
                            this.edit_change(p, c, cx, |change| change.state = state);
                        }
                    }));
                    let input = |text: Option<&String>,
                                 placeholder: &'static str,
                                 window: &mut Window,
                                 cx: &mut Context<RecordSheet>| {
                        cx.new(|cx| {
                            InputState::new(window, cx)
                                .placeholder(placeholder)
                                .default_value(text.cloned().unwrap_or_default())
                        })
                    };
                    let belief = input(change.belief.as_ref(), "Belief: what they believe instead", window, cx);
                    let source = input(change.source.as_ref(), "Source: an entity id, or words", window, cx);
                    for (input, which) in [(&belief, Text::Belief), (&source, Text::Source)] {
                        subscriptions.push(cx.subscribe(input, move |this, _, event: &InputEvent, cx| {
                            if matches!(event, InputEvent::Change) {
                                this.change_text_edited(p, c, which, cx);
                            }
                        }));
                    }
                    ChangeRow { state, belief, source }
                })
                .collect()
        })
        .collect();
    (rows, subscriptions)
}

/// "● Knows": a state's icon and name, as the knowledge matrix shows it.
fn state_label(state: KnowledgeState) -> String {
    format!("{} {}", state_icon(state), state.label())
}

impl RecordSheet {
    pub(super) fn fact(&self) -> Option<&FactForm> {
        match &self.form {
            Form::Fact(f) => Some(f),
            Form::Event(_) | Form::Thread(_) => None,
        }
    }

    /// Change one change of one character.
    pub(super) fn edit_change(&mut self, p: usize, c: usize, cx: &mut Context<Self>, edit: impl FnOnce(&mut Change)) {
        self.modify(cx, |form| {
            if let Form::Fact(f) = form
                && let Some(change) = f.record.states.get_mut(p).and_then(|s| s.changes.get_mut(c))
            {
                edit(change);
            }
        });
    }

    fn change_text_edited(&mut self, p: usize, c: usize, which: Text, cx: &mut Context<Self>) {
        let Some(row) = self.fact().and_then(|f| f.rows.get(p)?.get(c)) else { return };
        let input = match which {
            Text::Belief => &row.belief,
            Text::Source => &row.source,
        };
        let text = input.read(cx).value().trim().to_owned();
        let value = (!text.is_empty()).then_some(text);
        self.edit_change(p, c, cx, |change| match which {
            Text::Belief => change.belief = value,
            Text::Source => change.source = value,
        });
    }

    /// Change the fact's characters or their changes, then make the rows'
    /// controls again.
    fn restructure(&mut self, window: &mut Window, cx: &mut Context<Self>, edit: impl FnOnce(&mut Fact)) {
        self.modify(cx, |form| {
            if let Form::Fact(f) = form {
                edit(&mut f.record);
            }
        });
        let Form::Fact(form) = &self.form else { return };
        let record = form.record.clone();
        let (rows, subscriptions) = build_rows(&record, window, cx);
        if let Form::Fact(form) = &mut self.form {
            form.rows = rows;
            form._rows = subscriptions;
        }
        cx.notify();
    }

    /// Ask for a character (or the reader) to add, with one change:
    /// unaware from the start.
    pub(super) fn pick_character(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        Picker::open(
            "Add a character…",
            items,
            move |picked, window, cx| {
                let Some(who) = whos.get(picked).cloned() else { return };
                this.update(cx, |sheet, cx| {
                    sheet.restructure(window, cx, |fact| {
                        let changes = vec![Change::new(KnowledgeState::Unaware, Anchor::Start)];
                        fact.states.push(CharacterStates { who, changes, extra: toml::Table::new() });
                    })
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn remove_character(&mut self, p: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.restructure(window, cx, |fact| {
            if p < fact.states.len() {
                fact.states.remove(p);
            }
        });
    }

    /// Add a change after a character's last (knowing it, from the start),
    /// and ask where it happens.
    pub(super) fn add_change(&mut self, p: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut added = None;
        self.restructure(window, cx, |fact| {
            if let Some(person) = fact.states.get_mut(p) {
                person.changes.push(Change::new(KnowledgeState::Knows, Anchor::Start));
                added = Some(person.changes.len() - 1);
            }
        });
        if let Some(c) = added {
            self.pick_anchor(p, c, window, cx);
        }
    }

    pub(super) fn remove_change(&mut self, p: usize, c: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.restructure(window, cx, |fact| {
            if let Some(person) = fact.states.get_mut(p)
                && c < person.changes.len()
            {
                person.changes.remove(c);
            }
        });
    }

    /// Ask where a change happens: from the start, at a scene, at an event.
    pub(super) fn pick_anchor(&mut self, p: usize, c: usize, window: &mut Window, cx: &mut Context<Self>) {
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
        Picker::open(
            "Where does it change? The start, a scene or an event…",
            items,
            move |picked, _, cx| {
                let Some(anchor) = anchors.get(picked).cloned() else { return };
                this.update(cx, |sheet, cx| sheet.edit_change(p, c, cx, |change| change.set_anchor(anchor))).ok();
            },
            window,
            cx,
        );
    }

    /// Ask which entity a change's source is, and write its id.
    pub(super) fn pick_source(&mut self, p: usize, c: usize, window: &mut Window, cx: &mut Context<Self>) {
        let entities: Vec<Slug> = self.lookup.entities.iter().map(|e| e.id.clone()).collect();
        let items =
            self.lookup.entities.iter().map(|e| PickerItem::new(e.name.clone()).detail(e.detail.clone())).collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Learned it from…",
            items,
            move |picked, window, cx| {
                let Some(id) = entities.get(picked).cloned() else { return };
                this.update(cx, |sheet, cx| {
                    if let Some(row) = sheet.fact().and_then(|f| f.rows.get(p)?.get(c)) {
                        row.source.update(cx, |input, cx| input.set_value(id.to_string(), window, cx));
                    }
                    sheet.edit_change(p, c, cx, |change| change.source = Some(id.to_string()));
                })
                .ok();
            },
            window,
            cx,
        );
    }

    /// What a change's anchor button says, and whether it's sound.
    pub(super) fn anchor_label(&self, change: &Change) -> (String, bool) {
        match change.anchor() {
            Some(Anchor::Start) => ("From the start".into(), true),
            Some(Anchor::Scene(id)) => {
                let (name, found) = self.lookup.label(Target::Scene, id.as_str());
                (format!("At scene: {name}"), found)
            }
            Some(Anchor::Event(id)) => {
                let (name, found) = self.lookup.label(Target::Event, id.as_str());
                (format!("At event: {name}"), found)
            }
            None => ("No single anchor: choose one".into(), false),
        }
    }
}

pub(super) fn render(sheet: &mut RecordSheet, _window: &mut Window, cx: &mut Context<RecordSheet>) -> AnyElement {
    let Some(form) = sheet.fact() else { unreachable!("a fact's sheet") };
    let theme = cx.theme();
    let (muted, danger, border) = (theme.muted_foreground, theme.danger, theme.border);
    let truth = form_row("Truth", cx).child(
        h_flex()
            .gap_2()
            .child(div().w(px(160.)).child(Select::new(&form.truth).small().menu_width(px(160.))))
            .child(div().text_xs().text_color(muted).child("Whether the statement is true in the story.")),
    );

    let people = form.record.states.iter().enumerate().map(|(p, person)| {
        let (name, found) = sheet.lookup.who_label(&person.who);
        let detail = match person.who.as_str() {
            READER => "For dramatic irony".to_owned(),
            who => sheet.lookup.get(Target::Entity, who).map_or_else(|| who.to_owned(), |n| n.detail.clone()),
        };
        let open = Slug::new(person.who.as_str()).ok().filter(|_| found && person.who != READER);
        let single = person.changes.len() == 1;
        let changes = person.changes.iter().enumerate().map(|(c, change)| {
            let row = form.rows.get(p).and_then(|r| r.get(c));
            let (anchor, sound) = sheet.anchor_label(change);
            let source_name = change
                .source
                .as_deref()
                .and_then(|s| sheet.lookup.get(Target::Entity, s))
                .map(|n| format!("→ {}", n.name));
            let color = state_color(change.state, cx);
            v_flex()
                .gap_1()
                .py_1()
                .pl_2()
                .border_l_2()
                .border_color(color)
                .child(
                    h_flex()
                        .gap_2()
                        .children(row.map(|row| {
                            div().w(px(190.)).flex_none().child(Select::new(&row.state).small().menu_width(px(200.)))
                        }))
                        .child(
                            Button::new(SharedString::from(format!("anchor-{p}-{c}")))
                                .outline()
                                .small()
                                .label(anchor)
                                .when(!sound, |this| this.text_color(danger))
                                .tooltip("Where it changes: the start, a scene or an event")
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.pick_anchor(p, c, window, cx)
                                })),
                        )
                        .child(div().flex_1())
                        .child(
                            Button::new(SharedString::from(format!("remove-change-{p}-{c}")))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .tab_stop(false)
                                .disabled(single)
                                .tooltip(if single {
                                    "A character keeps at least one change"
                                } else {
                                    "Remove the change"
                                })
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.remove_change(p, c, window, cx)
                                })),
                        ),
                )
                .children(row.map(|row| {
                    h_flex()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(Input::new(&row.belief).small()))
                        .child(div().flex_1().min_w_0().child(Input::new(&row.source).small()))
                        .child(
                            Button::new(SharedString::from(format!("source-{p}-{c}")))
                                .ghost()
                                .xsmall()
                                .label("Entity…")
                                .tab_stop(false)
                                .tooltip("Choose who they learned it from")
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.pick_source(p, c, window, cx)
                                })),
                        )
                }))
                .children(source_name.map(|name| div().text_xs().text_color(muted).child(name)))
        });
        v_flex()
            .gap_1()
            .pt_2()
            .border_t_1()
            .border_color(border)
            .child(
                h_flex()
                    .gap_2()
                    .child(match open {
                        Some(id) => Button::new(SharedString::from(format!("who-{p}")))
                            .ghost()
                            .small()
                            .label(name)
                            .font_semibold()
                            .tooltip("Open")
                            .on_click(
                                cx.listener(move |this, _: &ClickEvent, _, cx| this.open(Target::Entity, &id, cx)),
                            )
                            .into_any_element(),
                        None => div()
                            .px_1()
                            .text_sm()
                            .font_semibold()
                            .when(!found, |this| this.text_color(danger))
                            .child(name)
                            .into_any_element(),
                    })
                    .child(div().text_xs().text_color(muted).child(detail))
                    .child(div().flex_1())
                    .child(
                        Button::new(SharedString::from(format!("add-change-{p}")))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .label("Change…")
                            .tooltip("Add a change")
                            .on_click(
                                cx.listener(move |this, _: &ClickEvent, window, cx| this.add_change(p, window, cx)),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("remove-who-{p}")))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Delete)
                            .tab_stop(false)
                            .tooltip("Remove the character from this fact")
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.remove_character(p, window, cx)
                            })),
                    ),
            )
            .children(changes)
    });
    let people: Vec<AnyElement> = people.map(IntoElement::into_any_element).collect();
    let empty = people.is_empty();
    v_flex()
        .gap_2()
        .child(truth)
        .child(
            v_flex()
                .gap_2()
                .child(v_flex().pt_2().child(div().font_semibold().text_sm().child("Who knows")).child(
                    div().text_xs().text_color(muted).child(
                        "Each character's state changes from the start, at a scene or at an event; before \
                             the first change they're unaware.",
                    ),
                ))
                .children(people)
                .when(empty, |this| this.child(div().text_sm().text_color(muted).child("No one yet.")))
                .child(
                    h_flex().child(
                        Button::new("add-character")
                            .small()
                            .outline()
                            .icon(IconName::Plus)
                            .label("Add character…")
                            .tooltip("Choose a character, to follow what they know of this fact")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.pick_character(window, cx))),
                    ),
                ),
        )
        .into_any_element()
}
