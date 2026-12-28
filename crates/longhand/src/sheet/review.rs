//! Codex feedback targets and an isolated copy of the field editors.
use super::*;
use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    input::Input,
    menu::{ContextMenuExt as _, PopupMenuItem},
    v_flex,
};
use longhand_core::review::{Target, TextSlot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackAction {
    Comment,
    Suggest,
    Report,
    Add,
}
impl FeedbackAction {
    pub const ALL: [Self; 4] = [Self::Comment, Self::Suggest, Self::Report, Self::Add];
    pub fn label(self) -> &'static str {
        match self {
            Self::Comment => "Add comment…",
            Self::Suggest => "Suggest change…",
            Self::Report => "Report issue…",
            Self::Add => "Add to issue…",
        }
    }
}

impl EntitySheet {
    pub fn focus_feedback_field(&mut self, key: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if key == Some("name") {
            return self.focus_name(window, cx);
        }
        if self.is_view_mode() {
            self.apply_mode(SheetMode::Edit, true, cx);
        }
        self.form_open = true;
        self.fields_collapsed = false;
        let handle_of = |field: &Field| match &field.control {
            Control::Line(input) => Some(input.read(cx).focus_handle(cx)),
            Control::Long(input) => Some(input.read(cx).focus_handle(cx)),
            Control::Choice(select) => Some(select.read(cx).focus_handle(cx)),
            Control::RefSelect(select) => Some(select.read(cx).focus_handle(cx)),
            Control::List(items) => items.first().map(|item| item.input.read(cx).focus_handle(cx)),
            Control::Bool | Control::Ref => None,
        };
        let first_visible = self
            .fields
            .iter()
            .enumerate()
            .filter(|(ix, _)| self.is_field_visible(*ix))
            .find_map(|(_, field)| handle_of(field));
        let summary = self
            .summary_index()
            .and_then(|ix| self.fields.get(ix))
            .and_then(handle_of);
        let target = key
            .and_then(|key| self.fields.iter().find(|field| field.def.key == key))
            .and_then(handle_of);
        match target.or(first_visible).or(summary) {
            Some(handle) => handle.focus(window, cx),
            // A note's name isn't edited here.
            None if self.note.is_some() => self.focus(window, cx),
            None => self.focus_name(window, cx),
        }
    }

    pub(crate) fn fix_field(&mut self, key:&str, source:&str, fix:&longhand_core::language::Fix, window:&mut Window,cx:&mut Context<Self>)->bool {
        let Some(field) = self.fields.iter().find(|f|f.def.key==key) else {return false};
        if source.get(fix.range.clone()).is_none(){return false;}
        match &field.control {
            Control::Line(input) if key=="summary"=>input.update(cx,|input,cx|{
                if input.value().as_ref()!=source{return false;}
                input.set_selected_range(fix.range.clone(),cx);
                input.replace(fix.text.clone(),window,cx);
                true
            }),
            Control::Long(input)=>input.update(cx,|input,cx|{
                if input.value().as_ref()!=source{return false;}
                input.set_selected_range(fix.range.clone(),cx);
                input.replace(fix.text.clone(),window,cx);
                true
            }),
            Control::Line(_) | Control::Choice(_) | Control::Bool | Control::List(_) | Control::RefSelect(_) | Control::Ref =>false,
        }
    }

    pub(crate) fn reveal_feedback(
        &mut self,
        field: Option<&str>,
        range: Option<std::ops::Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(key) = field {
            self.focus_feedback_field(Some(key), window, cx);
            let Some(range) = range else { return };
            if key == "name" {
                self.name.update(cx, |name, cx| name.set_selected_range(range, cx));
            } else if let Some(field) = self.fields.iter().find(|f| f.def.key == key) {
                match &field.control {
                    Control::Line(input) => input.update(cx, |input, cx| input.set_selected_range(range, cx)),
                    Control::Long(input) => input.update(cx, |input, cx| input.set_selected_range(range, cx)),
                    Control::Choice(_) | Control::Bool | Control::List(_) | Control::RefSelect(_) | Control::Ref => {}
                }
            }
        } else if let Some(range) = range {
            self.body.update(cx, |editor, cx| {
                editor.focus(window, cx);
                editor.select_range(range, window, cx);
            });
        }
    }

    pub(crate) fn set_review_counts(&mut self, counts: BTreeMap<String, usize>, cx: &mut Context<Self>) {
        if self.review_counts.as_ref() != Some(&counts) {
            self.review_counts = Some(counts);
            cx.notify();
        }
    }

    /// The inspector has focus. Read the selection in the original slot
    /// directly instead of inferring the target from the focused control.
    pub(crate) fn placement_target(&self,slot:&TextSlot,cx:&App)->Option<Target>{
        let range=match slot{
            TextSlot::Notes=>self.body.read(cx).passage_range(cx),
            TextSlot::Field(key) if key=="name"=>self.name.read(cx).selected_range(),
            TextSlot::Field(key)=>match &self.fields.iter().find(|f|&f.def.key==key)?.control{
                Control::Line(input)=>input.read(cx).selected_range(),
                Control::Long(input)=>input.read(cx).selected_range(),
                Control::Choice(_) | Control::Bool | Control::List(_) | Control::RefSelect(_) | Control::Ref=>return None,
            },
        };
        (!range.is_empty()).then(||Target::EntryText(self.id().clone(),slot.clone(),range))
    }

    pub(crate) fn review_target(&self, window: &Window, cx: &App, suggest: bool) -> Target {
        let id = self.id().clone();
        let body = self.body.read(cx);
        let range = body.passage_range(cx);
        if !range.is_empty() || suggest && !self.is_view_mode() && body.text_focused(window, cx) {
            return Target::EntryText(id, TextSlot::Notes, range);
        }
        if self.name.read(cx).focus_handle(cx).is_focused(window) {
            let range = self.name.read(cx).selected_range();
            if !range.is_empty() {
                return Target::EntryText(id, TextSlot::Field("name".into()), range);
            }
            return Target::Field(id, "name".into());
        }
        if let Some(field) = self.fields.iter().find(|f| self.field_focused(f, window, cx)) {
            let key = field.def.key.clone();
            let selection = match &field.control {
                Control::Line(input) if field.def.kind == FieldKind::Text => Some(input.read(cx).selected_range()),
                Control::Long(input) if field.def.kind == FieldKind::Longtext => Some(input.read(cx).selected_range()),
                Control::Line(_)
                | Control::Long(_)
                | Control::Choice(_)
                | Control::Bool
                | Control::List(_)
                | Control::RefSelect(_)
                | Control::Ref => None,
            };
            if let Some(range) = selection.filter(|r| !r.is_empty()) {
                return Target::EntryText(id, TextSlot::Field(key), range);
            }
            return Target::Field(id, key);
        }
        Target::Entry(id)
    }

    pub(super) fn review_button(&self, key: Option<String>, cx: &mut Context<Self>) -> Option<Button> {
        let count = self
            .review_counts
            .as_ref()?
            .get(key.as_deref().unwrap_or_default())
            .copied()
            .unwrap_or_default();
        let label = if count == 0 {
            "Review".into()
        } else {
            format!("Review · {count}")
        };
        let id = SharedString::from(format!("sheet-review-{}", key.as_deref().unwrap_or_default()));
        Some(
            Button::new(id.clone())
                .debug_selector(move || id.to_string())
                .small()
                .ghost()
                .label(label)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(EntitySheetEvent::Review(key.clone())))),
        )
    }
    pub(super) fn review_count(&self, key: &str, cx: &mut Context<Self>) -> Option<Button> {
        self.review_counts.as_ref()?.get(key)?;
        self.review_button(Some(key.to_owned()), cx)
    }
    pub(super) fn field_review(&self, field: &Field, label: impl IntoElement, cx: &mut Context<Self>) -> AnyElement {
        if self.review_counts.is_none() {
            return label.into_any_element();
        }
        let key = field.def.key.clone();
        let weak = cx.weak_entity();
        v_flex()
            .id(SharedString::from(format!("field-review-{key}")))
            .debug_selector({
                let key = key.clone();
                move || format!("field-review-{key}")
            })
            .flex_none()
            .child(label)
            .children(self.review_count(&key, cx))
            .context_menu(move |menu, _, _| {
                FeedbackAction::ALL.into_iter().fold(menu, |menu, action| {
                    let weak = weak.clone();
                    let key = key.clone();
                    menu.item(PopupMenuItem::new(action.label()).on_click(move |_, _, cx| {
                        weak.update(cx, |_, cx| cx.emit(EntitySheetEvent::Feedback(action, key.clone())))
                            .ok();
                    }))
                })
            })
            .into_any_element()
    }

    pub(crate) fn is_draft(&self) -> bool {
        self.draft.is_some()
    }
    pub(crate) fn draft_for(&mut self, key: Option<String>) {
        self.draft = Some(key);
    }
    pub(crate) fn draft_values(&self, cx: &App) -> Result<EntityMeta, String> {
        if self.name.read(cx).value().trim().is_empty() {
            return Err("Enter a name.".into());
        }
        if let Some(error) = self.fields.iter().find_map(|f| f.error.as_ref()) {
            return Err(error.to_string());
        }
        Ok(self.meta.clone())
    }
    pub(super) fn render_draft(&self, key: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut fields = v_flex().gap_2();
        if key.is_none_or(|k| k == "name") {
            fields = fields.child(
                form_row_required("Name", cx).child(
                    div()
                        .debug_selector(|| "suggest-name".into())
                        .child(Input::new(&self.name)),
                ),
            );
        }
        for (ix, field) in self.fields.iter().enumerate() {
            if key.is_some_and(|k| k != field.def.key)
                || key.is_none() && !self.is_field_visible(ix)
                || matches!(
                    field.def.kind,
                    FieldKind::Facts | FieldKind::Knowledge | FieldKind::Travel
                )
            {
                continue;
            }
            fields = fields.child(self.render_field(ix, field, true, window, cx));
        }
        fields.into_any_element()
    }
}
