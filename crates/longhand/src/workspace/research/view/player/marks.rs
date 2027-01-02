//! Capture the playhead before opening a form. Always compare the previous record.
use super::*;
use gpui_kit::component::input::{Input, InputState};

impl ResearchView {
    pub(super) fn find_mark(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return };
        let Ok(marks) = &p.marks else { return };
        let mut ids = vec![];
        let mut items = vec![];
        for matching in [true, false] {
            for m in &marks.observations {
                if (p.verified.as_ref() == Some(&m.digest)) != matching {
                    continue;
                }
                ids.push(m.id.clone());
                let label = format!("{}  {}", m.label(), m.text.replace('\n', " "));
                items.push(PickerItem::new(label).detail(if matching {
                    "Observation"
                } else {
                    "Other versions"
                }));
            }
        }
        let view = cx.entity().downgrade();
        Picker::open(
            "Observations",
            items,
            move |i, _, cx| {
                view.update(cx, |v, cx| {
                    let Some(p) = &mut v.player else { return };
                    p.selected = ids.get(i).cloned();
                    p.line = None;
                    if let Some(mut s) = p.state() {
                        if let Some(m) = p.current()
                            && s.digest
                                .as_deref()
                                .is_some_and(|hash| m.matches(hash, s.duration))
                        {
                            s.clear_range();
                            s.seek(m.start_ms, false);
                        } else {
                            s.stop_range();
                        }
                    }
                    if let Some(id) = p.selected.as_deref().and_then(|id| Uuid::parse_str(id).ok()) {
                        v.flash_detail(id, cx);
                    }
                    cx.notify()
                })
                .ok();
            },
            w,
            cx,
        );
    }
    pub(super) fn mark_form(
        &mut self,
        k: &str,
        captured: Option<u64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = &mut self.player else { return };
        let Ok(marks) = p.marks.clone() else { return };
        let view = cx.entity().downgrade();
        let ws = self.workspace.clone();
        let old = if matches!(k, "edit" | "remove") {
            p.current().cloned()
        } else {
            None
        };
        if k == "remove" {
            if let Some(m) = old {
                w.open_alert_dialog(cx, move |a, _, _| {
                    let (ws, view, marks, id) = (ws.clone(), view.clone(), marks.clone(), m.id.clone());
                    a.confirm()
                        .title(format!("Remove observation at {}?", m.label()))
                        .description("To recover the text, select the earlier revision in History and choose Open as a copy…")
                        .ok_text("Remove")
                        .on_ok(move |_, _, cx| {
                            ws.update(cx, |ws, cx| {
                                let mut next = marks.clone();
                                next.observations.retain(|m| m.id != id);
                                match save(ws, &view, &marks, next, None, cx) {
                                    Ok(()) => true,
                                    Err(e) => { ws.report(e.into(), cx); false }
                                }
                            }).unwrap_or(true)
                        })
                });
            }
            return;
        }
        let start = if k == "o" {
            p.start
        } else {
            old.as_ref().map(|m| m.start_ms).or(captured)
        };
        let Some(start) = start else { return };
        let end = if k == "o" {
            captured
        } else {
            old.as_ref().and_then(|m| m.end_ms)
        };
        if k == "o" && end.is_none() {
            return;
        }
        let editable = old
            .as_ref()
            .is_none_or(|m| Some(&m.digest) == p.verified.as_ref());
        let id = old
            .as_ref()
            .map_or_else(|| Uuid::new_v4().to_string(), |m| m.id.clone());
        let was = p.state().is_some_and(|s| s.playing());
        let generation = p.generation;
        p.pause();
        if was {
            resume_after_form(view.clone(), generation, w)
        }
        let from = cx.new(|cx| InputState::new(w, cx).default_value(time(start)));
        let until = end.map(|e| cx.new(|cx| InputState::new(w, cx).default_value(time(e))));
        let (f, u) = (from.clone(), until.clone());
        let extra = Rc::new(move |_: &mut App| {
            let label = if u.is_some() { "Start *" } else { "Time *" };
            v_flex()
                .gap_1()
                .child(label)
                .child(Input::new(&f).disabled(!editable))
                .children(u.as_ref().map(|input| {
                    v_flex()
                        .gap_1()
                        .child("End *")
                        .child(Input::new(input).disabled(!editable))
                }))
                .into_any_element()
        });
        let initial = old.as_ref().map_or_else(String::new, |m| m.text.clone());
        let range = k == "o";
        let title = if old.is_some() {
            "Edit observation"
        } else {
            "Add observation"
        };
        let check = editable.then(|| recording_check(view.clone(), generation));
        let submit: crate::workspace::prompt::Submit = Rc::new(move |ws, text, _, cx| {
            if text.trim().is_empty() || text.len() > 16384 {
                return Err("Enter an observation up to 16 KiB.".into());
            }
            let (digest, start_ms, end_ms) = if editable {
                let (hash, duration) = verified(&view, generation, cx)?;
                let a = parse_time(&from.read(cx).value(), duration)
                    .ok_or("Enter a time within the recording.")?;
                let b = until
                    .as_ref()
                    .map(|input| {
                        parse_time(&input.read(cx).value(), duration)
                            .filter(|n| *n > a)
                            .ok_or("Enter an end after the start and within the recording.")
                    })
                    .transpose()?;
                (hash, a, b)
            } else {
                let prior = old.as_ref().ok_or("Missing observation.")?;
                (prior.digest.clone(), prior.start_ms, prior.end_ms)
            };
            let mut next = marks.clone();
            next.observations.retain(|m| m.id != id);
            next.observations.push(Observation {
                id: id.clone(),
                digest,
                start_ms,
                end_ms,
                text,
            });
            next.sort();
            save(ws, &view, &marks, next, Some(id.clone()), cx)?;
            if range {
                view.update(cx, |v, _| {
                    if let Some(p) = &mut v.player {
                        p.start = None
                    }
                })
                .ok();
            }
            Ok(())
        });
        ws.update(cx,|ws,cx|{
            let upgrade=ws.project.manifest.format<longhand_core::manifest::ITEM_LINKS_FORMAT;
            let label=if upgrade {
                concat!("Observation *\nSaving upgrades the project to format 14. ",
                    "Future snapshots and pushes omit reference files. Back up other checkouts first.")
            } else {"Observation *"};
            let button=if upgrade{"Upgrade and save"}else{"Save"};
            let input = cx.new(|cx| component::input::TextareaState::new(w,cx)
                .auto_grow(3,7).default_value(initial));
            ws.ask_after(crate::workspace::prompt::PromptBox::Text(input),title.into(),
                label.into(),button,submit,Some(extra),check,w,cx);
        }).ok();
    }
}

fn resume_after_form(view: WeakEntity<ResearchView>, generation: Uuid, w: &mut Window) {
    w.on_next_frame(move |w, cx| {
        if w.has_active_dialog(cx) {
            return resume_after_form(view, generation, w);
        }
        view.update(cx, |v, cx| {
            if let Some(p) = &v.player
                && p.generation == generation
                && let Some(mut s) = p.state()
            {
                let at = s.position();
                s.seek(at, true);
                cx.notify();
            }
        })
        .ok();
    });
}
pub(super) fn recording_check(
    view: WeakEntity<ResearchView>,
    generation: Uuid,
) -> crate::workspace::ask::Check {
    Rc::new(move |cx| {
        let view = view.clone();
        cx.spawn(async move |_, cx| {
            let mut ticket = None;
            loop {
                let checked = view
                    .read_with(cx, |v, _| {
                        let p = v.player.as_ref().filter(|p| p.generation == generation)?;
                        let mut s = p.state()?;
                        s.digest.as_ref()?;
                        let number = *ticket.get_or_insert_with(|| s.request_check());
                        Some(s.checked(number))
                    })
                    .ok()
                    .flatten();
                match checked {
                    Some(true) => return Ok(()),
                    None => return Err(
                        "Wait for the recording check or copy your text and reopen the recording."
                            .into(),
                    ),
                    Some(false) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(20))
                            .await
                    }
                }
            }
        })
    })
}

pub(super) fn verified(
    view: &WeakEntity<ResearchView>,
    generation: Uuid,
    cx: &App,
) -> Result<(String, u64), String> {
    view.read_with(cx, |v, _| {
        let p = v.player.as_ref().filter(|p| p.generation == generation)?;
        let s = p.state()?;
        Some((s.digest.clone()?, s.duration))
    })
    .ok()
    .flatten()
    .ok_or_else(|| {
        "Wait for the recording check or copy your text and reopen the recording.".into()
    })
}
pub(super) fn checkpoint(
    ws: &mut Workspace,
    view: &WeakEntity<ResearchView>,
    transcript: bool,
    cx: &mut Context<Workspace>,
) -> Result<Uuid, String> {
    let (path, original) = view
        .read_with(cx, |v, _| (v.path.clone(), v.identity))
        .map_err(|e| e.to_string())?;
    if ws.vcs.is_none()
        || !ws.save_all_to_leave(cx)
        || !ws.commit_first("File details unchanged", cx)
    {
        return Err("Could not save the previous version in History.".into());
    }
    if transcript {
        ws.project.enable_transcripts().map_err(|e| e.to_string())?
    } else if original.is_none()
        || ws.project.manifest.format < longhand_core::manifest::ITEM_LINKS_FORMAT
    {
        ws.project.enable_item_links().map_err(|e| e.to_string())?
    }
    let index = Index::read(ws.root()).map_err(|e| e.to_string())?;
    let id = ItemPath::parse(&path)
        .and_then(|p| index.find(&p))
        .filter(|id| original.is_none_or(|old| old == *id))
        .ok_or("The file changed. Reopen it.")?;
    view.update(cx, |v, _| v.identity = Some(id))
        .map_err(|e| e.to_string())?;
    Ok(id)
}
fn save(
    ws: &mut Workspace,
    view: &WeakEntity<ResearchView>,
    before: &Marks,
    next: Marks,
    selected: Option<String>,
    cx: &mut Context<Workspace>,
) -> Result<(), String> {
    let id = checkpoint(ws, view, false, cx)?;
    if !before.observations.is_empty() {
        media::require_checkpoint(ws.root(), id, None).map_err(|e| e.to_string())?;
    }
    next.save(ws.root(), id, before)
        .map_err(|e| e.to_string())?;
    view.update(cx, |v, cx| {
        v.arrival.clear();
        if let Some(p) = &mut v.player {
            if let Some(mut s) = p.state() {
                s.stop_range();
            }
            p.marks = Ok(next);
            p.selected = selected;
            p.line = None;
            cx.notify()
        }
    })
    .map_err(|e| e.to_string())?;
    ws.reload_related(cx);
    ws.commit(Some("Updated recording observations".into()), cx);
    Ok(())
}
