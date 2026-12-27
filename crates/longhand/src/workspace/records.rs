//! Commands on events, facts, threads and calendars
//! (`docs/design/ui/views/README.md`, "Binder"): new, rename, change id, delete,
//! approve agent item and the record sheet's Mark up to date, as for entities.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::Provenance;
use longhand_core::project::StoryTarget;
use longhand_core::story::{CalendarSystem, Event, Fact, RecordKind, StoryRecord as _, Thread};

use super::{Doc, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

/// "event", "fact", "thread".
fn noun(kind: RecordKind) -> &'static str {
    kind.key()
}

impl Workspace {
    // ---- Creating -------------------------------------------------------

    /// Ask for a title (a fact's statement), create the record, open it and
    /// focus its form.
    pub(super) fn new_record(&mut self, kind: RecordKind, window: &mut Window, cx: &mut Context<Self>) {
        let (title, detail) = match kind {
            RecordKind::Event => ("New event", "Title (for example “Mara arrives in Port Calder”)"),
            RecordKind::Fact => ("New fact", "Statement (for example “Admiral Hale is Mara's father.”)"),
            RecordKind::Thread => ("New thread", "Title (for example “The Inheritance”)"),
        };
        self.prompt(
            title,
            detail,
            String::new(),
            "Create",
            move |this, text, window, cx| {
                let created = match kind {
                    RecordKind::Event => this.project.create_record::<Event>(&text),
                    RecordKind::Fact => this.project.create_record::<Fact>(&text),
                    RecordKind::Thread => this.project.create_record::<Thread>(&text),
                };
                let id = created.map_err(|e| e.to_string())?;
                if kind == RecordKind::Event {
                    this.codex_changed(cx);
                }
                this.story_changed(cx);
                this.schedule_commit(cx);
                this.open_record(kind, id, false, window, cx);
                this.focus_open_later(window, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn new_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::assets::IconName as LucideIcon;

        let mut systems = vec![CalendarSystem::Custom];
        systems.extend(CalendarSystem::REAL_WORLD);
        let items: Vec<PickerItem> = systems
            .iter()
            .map(|&sys| {
                let icon = match sys {
                    CalendarSystem::Custom => LucideIcon::Sparkles.path(),
                    CalendarSystem::Gregorian | CalendarSystem::Julian | CalendarSystem::FrenchRepublican => {
                        LucideIcon::CalendarDays.path()
                    }
                    CalendarSystem::Chinese | CalendarSystem::Hebrew | CalendarSystem::Islamic => {
                        LucideIcon::Moon.path()
                    }
                    CalendarSystem::Persian => LucideIcon::Sun.path(),
                };
                let label = if sys == CalendarSystem::Custom {
                    "Fictional / custom calendar"
                } else {
                    sys.default_name()
                };
                PickerItem::new(label).icon(icon).detail(sys.summary())
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Add calendar…",
            items,
            move |ix, window, cx| {
                let Some(&sys) = systems.get(ix) else { return };
                this.update(cx, |this, cx| {
                    if sys == CalendarSystem::Custom {
                        this.prompt_fictional_calendar(window, cx);
                    } else {
                        let first_calendar = this.project.calendars().project_ids().is_empty()
                            && this.project.manifest.timeline.calendar.is_none();
                        match this.project.create_calendar_with_system(sys.default_name(), sys) {
                            Ok(id) => {
                                if first_calendar {
                                    // Ignore manifest write failure here; calendar file was created.
                                    this.project.set_default_calendar(Some(&id)).ok();
                                }
                                this.story_changed(cx);
                                this.schedule_commit(cx);
                                this.open_calendar(id, false, window, cx);
                                this.focus_open_later(window, cx);
                            }
                            Err(e) => this.report_error(e, cx),
                        }
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    fn prompt_fictional_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Name (for example “Calder Reckoning”); configure day length, weeks, months and festivals in the editor";
        self.prompt(
            "New fictional calendar",
            detail,
            String::new(),
            "Create",
            |this, name, window, cx| {
                let first_calendar = this.project.calendars().project_ids().is_empty()
                    && this.project.manifest.timeline.calendar.is_none();
                let id = this.project.create_calendar(&name).map_err(|e| e.to_string())?;
                if first_calendar {
                    // Ignore manifest write failure here; calendar file was created.
                    this.project.set_default_calendar(Some(&id)).ok();
                }
                this.story_changed(cx);
                this.schedule_commit(cx);
                this.open_calendar(id, false, window, cx);
                this.focus_open_later(window, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    /// Focus the open document once a dialog has closed and put focus back.
    fn focus_open_later(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            this.update_in(cx, |this, window, cx| this.focus_open(window, cx)).ok();
        })
        .detach();
    }

    // ---- Changing -------------------------------------------------------

    pub(super) fn record_title(&self, kind: RecordKind, id: &Slug) -> Option<String> {
        match kind {
            RecordKind::Event => self.project.record::<Event>(id).map(|r| r.title.clone()),
            RecordKind::Fact => self.project.record::<Fact>(id).map(|r| r.statement.clone()),
            RecordKind::Thread => self.project.record::<Thread>(id).map(|r| r.title.clone()),
        }
    }

    fn record_provenance_of(&self, kind: RecordKind, id: &Slug) -> Option<Provenance> {
        match kind {
            RecordKind::Event => self.project.record::<Event>(id).map(|r| r.provenance()),
            RecordKind::Fact => self.project.record::<Fact>(id).map(|r| r.provenance()),
            RecordKind::Thread => self.project.record::<Thread>(id).map(|r| r.provenance()),
        }
    }

    /// Rename an event or thread, or reword a fact. An open sheet has the
    /// title field; editing it there keeps one source of truth.
    pub(super) fn rename_record(&mut self, kind: RecordKind, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open(&BinderRef::story(kind, id.clone()))
            && let Some(Doc::Record(sheet)) = self.pane.open.as_ref().map(|open| &open.doc)
        {
            return sheet.update(cx, |sheet, cx| sheet.focus_title(window, cx));
        }
        let Some(current) = self.record_title(kind, &id) else { return };
        let (title, detail) = match kind {
            RecordKind::Event => ("Rename event", "Title"),
            RecordKind::Fact => ("Reword fact", "Statement"),
            RecordKind::Thread => ("Rename thread", "Title"),
        };
        self.prompt(
            title,
            detail,
            current,
            "Rename",
            move |this, text, _, cx| {
                let text = text.trim().to_owned();
                if text.is_empty() {
                    return Err(format!("A {} needs {}.", noun(kind), detail.to_lowercase()));
                }
                let gone = || format!("The {} no longer exists.", noun(kind));
                let saved = match kind {
                    RecordKind::Event => {
                        let mut record = this.project.record::<Event>(&id).cloned().ok_or_else(gone)?;
                        record.title = text;
                        this.project.save_record(record)
                    }
                    RecordKind::Fact => {
                        let mut record = this.project.record::<Fact>(&id).cloned().ok_or_else(gone)?;
                        record.statement = text;
                        this.project.save_record(record)
                    }
                    RecordKind::Thread => {
                        let mut record = this.project.record::<Thread>(&id).cloned().ok_or_else(gone)?;
                        record.title = text;
                        this.project.save_record(record)
                    }
                };
                saved.map_err(|e| e.to_string())?;
                this.story_changed(cx);
                this.schedule_commit(cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn change_record_id(&mut self, kind: RecordKind, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let what = kind.label();
        let detail = format!(
            "{what} ID (lowercase letters, digits and hyphens; also the file name). \
             Whatever refers to it is updated."
        );
        let title = format!("Change {} ID", noun(kind));
        self.prompt(
            title,
            detail,
            id.to_string(),
            "Change ID",
            move |this, new, window, cx| {
                let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
                this.before_rename(cx).map_err(|e| e.to_string())?;
                let changed = match kind {
                    RecordKind::Event => this.project.change_record_id::<Event>(&id, &new),
                    RecordKind::Fact => this.project.change_record_id::<Fact>(&id, &new),
                    RecordKind::Thread => this.project.change_record_id::<Thread>(&id, &new),
                };
                changed.map_err(|e| e.to_string())?;
                let (old, new) = (BinderRef::story(kind, id.clone()), BinderRef::story(kind, new));
                this.after_story_id_change(&old, &new, window, cx);
                this.commit_id_change(&id, &new, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    /// After an id changed: the open record or calendar follows (its form
    /// may hold references that changed on disk, so it's opened again), and
    /// so do the binder and the views.
    fn after_story_id_change(&mut self, old: &BinderRef, new: &BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        let mut reopen = false;
        if let Some(open) = &mut self.pane.open {
            if &open.target == old {
                open.target = new.clone();
            }
            reopen = matches!(open.doc, Doc::Record(_) | Doc::Calendar(_) | Doc::Entity(_));
        }
        self.documents_moved(|item| (item == old).then(|| new.clone()));
        if reopen {
            self.reopen(false, window, cx);
        }
        self.story_changed(cx);
        self.select_in_binder(new, cx);
    }

    /// Mark an `agent` record reviewed (`confirmed`).
    pub(super) fn mark_record_reviewed(&mut self, kind: RecordKind, id: Slug, cx: &mut Context<Self>) {
        // Unsaved edits make it the writer's (`human`) first.
        self.save_now(cx);
        let Some(current) = self.record_provenance_of(kind, &id) else { return };
        if current != Provenance::Agent {
            return self.report(format!("Nothing to review: {}.", current.label().to_lowercase()).into(), cx);
        }
        let result = match kind {
            RecordKind::Event => self.project.set_record_provenance::<Event>(&id, Provenance::Confirmed),
            RecordKind::Fact => self.project.set_record_provenance::<Fact>(&id, Provenance::Confirmed),
            RecordKind::Thread => self.project.set_record_provenance::<Thread>(&id, Provenance::Confirmed),
        };
        match result {
            Ok(()) => {
                self.notice = None;
                self.story_changed(cx);
                self.schedule_commit(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    // ---- Deleting -------------------------------------------------------

    pub(super) fn delete_record(&mut self, kind: RecordKind, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(title) = self.record_title(kind, &id) else { return };
        let target = match kind {
            RecordKind::Event => StoryTarget::Event(id.clone()),
            RecordKind::Fact => StoryTarget::Fact(id.clone()),
            RecordKind::Thread => StoryTarget::Thread(id.clone()),
        };
        let description = delete_description(self.project.story_references_to(&target).len(), None);
        let item = BinderRef::story(kind, id.clone());
        let heading = format!("Delete the {} “{title}”?", noun(kind));
        Self::confirm_delete(heading, &description, window, cx, move |ws, _, cx| {
            let Some(change) = ws.commit_before_deleting(&item, cx) else { return };
            if ws.is_open(&item) {
                ws.close_open(cx);
            }
            let deleted = match kind {
                RecordKind::Event => ws.project.delete_record::<Event>(&id),
                RecordKind::Fact => ws.project.delete_record::<Fact>(&id),
                RecordKind::Thread => ws.project.delete_record::<Thread>(&id),
            };
            match deleted {
                Ok(()) => {
                    ws.story_changed(cx);
                    ws.schedule_commit(cx);
                    ws.record_change(change, cx);
                }
                Err(e) => ws.report_error(e, cx),
            }
        });
    }

    // ---- Calendars ------------------------------------------------------

    /// Whether a calendar has a file in the project; the built-in Gregorian
    /// (without one) can't be renamed, renumbered or deleted.
    fn calendar_file(&mut self, id: &Slug, what: &str, cx: &mut Context<Self>) -> Option<String> {
        let text = self.project.calendar_text(id).map(str::to_owned);
        if text.is_none() {
            self.report(
                format!(
                    "The built-in {id} calendar has no file to {what}. A calendar file with the id {id} would \
                     replace it."
                )
                .into(),
                cx,
            );
        }
        text
    }

    /// Change a calendar's `name`, keeping the rest of its file as typed.
    /// An open calendar has its text; editing it there keeps one source of
    /// truth.
    pub(super) fn rename_calendar(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.calendar_file(&id, "rename", cx) else { return };
        if self.project.calendars().get(&id).is_some_and(longhand_core::story::Calendar::is_real_world) {
            self.report("Built-in calendars can't be renamed.".into(), cx);
            return;
        }
        if self.is_open(&BinderRef::Calendar(id.clone())) {
            return self.focus_open(window, cx);
        }
        let name = self.project.calendars().get(&id).map(|c| c.name.clone()).unwrap_or_default();
        self.prompt(
            "Rename calendar",
            "Name",
            name,
            "Rename",
            move |this, name, _, cx| {
                let name = name.trim();
                if name.is_empty() {
                    return Err("A calendar needs a name.".into());
                }
                let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
                // Through the entry, as `doc["name"]` would: keeps the comment above the key.
                *doc.entry("name").or_insert(toml_edit::Item::None) = toml_edit::value(name);
                this.project.save_calendar_text(&id, &doc.to_string()).map_err(|e| e.to_string())?;
                this.story_changed(cx);
                this.schedule_commit(cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn change_calendar_id(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_file(&id, "renumber", cx).is_none() {
            return;
        }
        let detail = "Calendar ID (lowercase letters, digits and hyphens; also the file name). \
                      Times, dates and calendars that name it, and longhand.toml, are updated.";
        self.prompt(
            "Change calendar ID",
            detail,
            id.to_string(),
            "Change ID",
            move |this, new, window, cx| {
                let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
                this.before_rename(cx).map_err(|e| e.to_string())?;
                this.project.change_calendar_id(&id, &new).map_err(|e| e.to_string())?;
                let (old, new) = (BinderRef::Calendar(id.clone()), BinderRef::Calendar(new));
                this.after_story_id_change(&old, &new, window, cx);
                this.commit_id_change(&id, &new, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn delete_calendar(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_file(&id, "delete", cx).is_none() {
            return;
        }
        let name = self.project.calendars().get(&id).map_or_else(|| id.to_string(), |c| c.name.clone());
        let references = self.project.story_references_to(&StoryTarget::Calendar(id.clone())).len();
        let default = self.project.manifest.timeline.calendar.as_ref() == Some(&id);
        let description = delete_description(
            references,
            default.then_some(
                " It's the default calendar: until longhand.toml names another, dates are read as Gregorian.",
            ),
        );
        let heading = format!("Delete the calendar “{name}”?");
        Self::confirm_delete(heading, &description, window, cx, move |ws, _, cx| {
            let item = BinderRef::Calendar(id.clone());
            let Some(change) = ws.commit_before_deleting(&item, cx) else { return };
            if ws.is_open(&item) {
                ws.close_open(cx);
            }
            match ws.project.delete_calendar(&id) {
                Ok(()) => {
                    ws.story_changed(cx);
                    ws.schedule_commit(cx);
                    ws.record_change(change, cx);
                }
                Err(e) => ws.report_error(e, cx),
            }
        });
    }
}

/// What a delete dialog says: the file goes, history keeps it, and how many
/// references are left pointing nowhere.
pub(super) fn delete_description(references: usize, extra: Option<&str>) -> String {
    let mut description = "Longhand saves the file in project history before removing it.".to_owned();
    match references {
        0 => {}
        1 => description.push_str(" One reference to it is left in place and will point nowhere."),
        n => description.push_str(&format!(" {n} references to it are left in place and will point nowhere.")),
    }
    description.push_str(extra.unwrap_or_default());
    description
}
