//! The schema selector and the extra settings specific to a Codex type.

use super::*;
use crate::workspace::{Doc, doc::NoteDoc};

impl Page {
    pub(in crate::workspace) fn select(&mut self, target: String, cx: &mut Context<Self>) {
        self.target = target;
        self.editing = None;
        self.details = None;
        self.error = None;
        cx.notify();
    }

    pub(super) fn codex_id(&self) -> Option<Slug> {
        Slug::new(self.target.strip_prefix("codex:")?).ok()
    }

    pub(super) fn definitions(&self, p: &Project) -> Vec<Field> {
        if let Some(id) = self.codex_id() {
            return p
                .entity_type(&id)
                .into_iter()
                .flat_map(|ty| &ty.fields)
                .map(|def| def.field(&self.target))
                .collect();
        }
        p.manifest.manuscript.fields.clone()
    }

    pub(in crate::workspace) fn edit_details(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = self.workspace.upgrade() else {
            return;
        };
        let Some(id) = self.codex_id() else { return };
        let Some(ty) = ws.read(cx).project.entity_type(&id).cloned() else {
            return;
        };
        let usage = ws.read(cx).type_usage(&id);
        let editor = cx.new(|cx| TypeEditor::new(id, ty.clone(), usage, window, cx));
        editor.update(cx, |e, cx| e.focus(window, cx));
        self.details = Some((ty, editor));
        self.error = None;
        cx.notify();
    }

    fn save_details(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let Some((before, editor)) = &self.details else {
            return Ok(());
        };
        let ty = editor.read(cx).entity_type(cx)?;
        let id = self.codex_id().ok_or("Choose a type.")?;
        let ws = self.workspace.upgrade().ok_or("Project closed.")?;
        ws.update(cx, |ws, cx| {
            if ws.project.entity_type(&id) != Some(before) {
                return Err("This type changed. Cancel and reopen it.".into());
            }
            ws.save_both(cx)?;
            ws.save_schema(&id, ty, window, cx)
        })?;
        self.details = None;
        Ok(())
    }

    fn choice(&self, target: String, name: &str, cx: &Context<Self>) -> Button {
        let selector = format!("schema-{target}");
        Button::new(SharedString::from(selector.clone()))
            .xsmall()
            .outline()
            .label(name.to_owned())
            .selected(self.target == target)
            .debug_selector(move || selector)
            .on_click(cx.listener(move |this, _, _, cx| this.select(target.clone(), cx)))
    }

    fn selector(&self, p: &Project, cx: &Context<Self>) -> Div {
        let row = |name| {
            h_flex().gap_1().flex_wrap().child(
                div()
                    .text_sm()
                    .w(px(92.))
                    .text_color(cx.theme().muted_foreground)
                    .child(name),
            )
        };
        let mut manuscript = row("Manuscript");
        for level in p.levels().iter() {
            manuscript =
                manuscript.child(self.choice(format!("level:{}", level.id), &level.name, cx));
        }
        manuscript = manuscript.child(self.choice("scene".into(), "Scene", cx));
        let mut missing = std::collections::BTreeSet::new();
        for f in &p.manifest.manuscript.fields {
            if f.target != "scene"
                && !p.levels().iter().any(|l| f.on_level(&l.id))
                && missing.insert(&f.target)
            {
                manuscript = manuscript.child(self.choice(
                    f.target.clone(),
                    &format!("Missing {}", f.target),
                    cx,
                ));
            }
        }
        let mut codex = row("Codex");
        for (id, ty) in p.entity_types() {
            codex = codex.child(self.choice(format!("codex:{id}"), &ty.name, cx));
        }
        codex = codex.child(
            Button::new("schema-new")
                .xsmall()
                .ghost()
                .label("+ New type…")
                .debug_selector(|| "schema-new".into())
                .on_click(cx.listener(|this, _, w, cx| {
                    if let Some(ws) = this.workspace.upgrade() {
                        ws.update(cx, |ws, cx| ws.new_schema_type(w, cx));
                    }
                })),
        );
        v_flex().gap_2().pt_2().child(manuscript).child(codex)
    }

    fn title(&self, p: &Project) -> String {
        if self.target == "scene" {
            return "Scene".into();
        }
        if let Some(id) = self.codex_id()
            && let Some(ty) = p.entity_type(&id)
        {
            return ty.name.clone();
        }
        p.levels()
            .iter()
            .find(|level| self.target.strip_prefix("level:") == Some(level.id.as_str()))
            .map_or_else(|| format!("Missing {}", self.target), |l| l.name.clone())
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ws) = self.workspace.upgrade() else {
            return v_flex();
        };
        let p = &ws.read(cx).project;
        let title = self.title(p);
        let page = if let Some(edit) = &self.editing {
            v_flex()
                .child(div().font_semibold().child(format!("{title} fields")))
                .child(self.form(edit, p, cx))
        } else if let Some((_, editor)) = &self.details {
            v_flex().gap_2().child(editor.clone()).child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("save-type")
                            .small()
                            .primary()
                            .label("Save type")
                            .debug_selector(|| "save-type".into())
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.error = this.save_details(w, cx).err();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("cancel-type")
                            .small()
                            .outline()
                            .label("Cancel")
                            .on_click(
                                cx.listener(|this, _, _, cx| this.select(this.target.clone(), cx)),
                            ),
                    ),
            )
        } else {
            v_flex()
                .gap_2()
                .child(self.selector(p, cx))
                .child(self.group(self.target.clone(), title, p, cx))
        };
        page.children(
            self.error
                .clone()
                .map(|e| div().text_color(cx.theme().warning).child(e)),
        )
    }
}

impl Workspace {
    pub(super) fn save_schema(
        &mut self,
        id: &Slug,
        ty: EntityType,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let old = self
            .project
            .entity_type(id)
            .ok_or("Type removed.")?
            .plural
            .clone();
        let new = ty.plural.clone();
        self.project.save_entity_type(id, ty).map_err(|e| e.to_string())?;
        for pane in self.panes() {
            let (sheet, schema) = match pane.open.as_ref().map(|o| &o.doc) {
                Some(Doc::Entity(sheet)) if sheet.read(cx).entity_type().and_then(|t| t.id.as_ref()) == Some(id) =>
                    (sheet, self.project.entity_type(id).cloned()),
                Some(Doc::Note(NoteDoc::Fields { sheet, meta })) if meta.kind().as_ref() == Some(id) =>
                    (sheet, self.note_type(meta)),
                _ => continue,
            };
            if let Some(schema) = schema {
                sheet.update(cx, |sheet, cx| sheet.set_schema(schema, &self.project, window, cx));
            }
        }
        self.codex_changed(cx);
        self.search_changed(cx);
        self.refresh_planning(cx);
        if old != new {
            self.commit_move(&format!("codex/{old}"), &format!("codex/{new}"), cx);
        } else {
            self.schedule_commit(cx);
        }
        Ok(())
    }
}
