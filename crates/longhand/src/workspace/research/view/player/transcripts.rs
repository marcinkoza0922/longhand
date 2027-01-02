//! Explicit transcript import, edition selection and offline cue search.
use super::*;
use marks::{checkpoint, verified};

impl ResearchView {
    pub(super) fn load_transcript(
        &mut self,
        hash: String,
        window: Option<&Window>,
        cx: &mut Context<Self>,
    ) {
        let (Some(id), Some(p)) = (self.identity, &mut self.player) else {
            return;
        };
        p.request = Uuid::new_v4();
        let request = p.request;
        let root = self.root.clone();
        let task = cx.background_spawn(async move { transcript::read(&root, id, &hash) });
        let apply = move |v: &mut Self,
                          result: longhand_core::Result<Option<Saved>>,
                          cx: &mut Context<Self>| {
            let Some(p) = &mut v.player else { return false };
            if p.request != request {
                return false;
            }
            p.line = None;
            p.text = None;
            p.message = None;
            match result {
                Ok(Some(t)) => {
                    if let Some(duration) = p
                        .state()
                        .filter(|s| s.digest.as_ref() == Some(&t.transcript.digest))
                        .map(|s| s.duration)
                        && t.transcript.check(&t.transcript.digest, duration).is_err()
                    {
                        p.message = Some("Transcript times exceed the recording.".into());
                        cx.notify();
                        return false;
                    }
                    p.text = Some(Arc::new(t));
                }
                Ok(None) => p.message = Some("Transcript unavailable.".into()),
                Err(e) => p.message = Some(e.to_string()),
            }
            cx.notify();
            p.text.is_some()
        };
        if let Some(w) = window {
            cx.spawn_in(w, async move |view, cx| {
                let result = task.await;
                view.update_in(cx, |v, w, cx| {
                    if apply(v, result, cx) {
                        v.cues(w, cx)
                    }
                })
                .ok();
            })
            .detach();
        } else {
            cx.spawn(async move |view, cx| {
                let result = task.await;
                view.update(cx, |v, cx| apply(v, result, cx)).ok();
            })
            .detach();
        }
    }
    pub(super) fn browse_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return };
        let hashes = p.editions.clone();
        if let [hash] = hashes.as_slice() {
            return self.load_transcript(hash.clone(), Some(w), cx);
        }
        let view = cx.entity().downgrade();
        let items = hashes
            .iter()
            .map(|hash| {
                PickerItem::new(format!(
                    "{} · {}",
                    if p.verified.as_ref() == Some(hash) {
                        "This recording"
                    } else {
                        "Other versions"
                    },
                    hash.chars().take(12).collect::<String>()
                ))
            })
            .collect();
        Picker::open(
            "Choose a transcript",
            items,
            move |i, w, cx| {
                if let Some(hash) = hashes.get(i) {
                    view.update(cx, |v, cx| v.load_transcript(hash.clone(), Some(w), cx))
                        .ok();
                }
            },
            w,
            cx,
        );
    }
    fn cues(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.player.as_ref().and_then(|p| p.text.clone()) else {
            return;
        };
        let items = t
            .transcript
            .cues
            .iter()
            .map(|c| {
                PickerItem::new(format!(
                    "{}  {}",
                    time(c.start_ms),
                    c.text.replace('\n', " ")
                ))
            })
            .collect();
        let view = cx.entity().downgrade();
        Picker::open(
            t.transcript.title.clone(),
            items,
            move |i, _, cx| {
                view.update(cx, |v, cx| {
                    let Some(p) = &mut v.player else { return };
                    if p.text.as_ref().is_none_or(|s| !Arc::ptr_eq(s, &t)) {
                        return;
                    }
                    p.line = Some(i);
                    p.selected = None;
                    v.arrival.clear();
                    if let Some(mut s) = p.state() {
                        if let Some(cue) = t.transcript.cues.get(i)
                            && s.digest.as_ref() == Some(&t.transcript.digest)
                            && cue.end_ms <= s.duration
                        {
                            s.clear_range();
                            s.seek(cue.start_ms, false)
                        } else {
                            s.stop_range();
                        }
                    }
                    cx.notify();
                })
                .ok();
            },
            w,
            cx,
        );
    }
    pub(super) fn import_transcript(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return };
        let generation = p.generation;
        let Some((hash, duration)) = p
            .state()
            .and_then(|s| Some((s.digest.clone()?, s.duration)))
        else {
            return;
        };
        let paths = cx.prompt_for_paths(PathPromptOptions {
            directory: None,
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import transcript".into()),
        });
        let (id, root) = (self.identity, self.root.clone());
        cx.spawn_in(w, async move |view, cx| {
            let Ok(Ok(Some(files))) = paths.await else {
                return;
            };
            let Some(path) = files.into_iter().next() else {
                return;
            };
            let result = cx
                .background_spawn(async move {
                    let t = Transcript::import(&path, &hash, duration)?;
                    let previous = id
                        .map(|id| transcript::read(&root, id, &hash))
                        .transpose()?
                        .flatten();
                    Ok::<_, longhand_core::Error>((t, previous.map(Arc::new)))
                })
                .await;
            view.update_in(cx, |v, w, cx| match result {
                Ok((next, before)) => {
                    v.confirm_text(before, Some(Arc::new(next)), generation, w, cx)
                }
                Err(e) => {
                    if let Some(p) = &mut v.player {
                        p.message = Some(e.to_string());
                        cx.notify()
                    }
                }
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn remove_text(&self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = &self.player
            && let Some(t) = &p.text
        {
            self.confirm_text(Some(t.clone()), None, p.generation, w, cx)
        }
    }
    fn confirm_text(
        &self,
        before: Option<Arc<Saved>>,
        next: Option<Arc<Transcript>>,
        generation: Uuid,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity().downgrade();
        let ws = self.workspace.clone();
        let upgrade = ws
            .read_with(cx, |ws, _| {
                ws.project.manifest.format < longhand_core::manifest::TRANSCRIPT_FORMAT
            })
            .unwrap_or(true);
        let (action, detail) = if let Some(t) = &next {
            let preview = t
                .cues
                .iter()
                .take(3)
                .map(|c| {
                    format!(
                        "{}  {}",
                        time(c.start_ms),
                        c.text.chars().take(100).collect::<String>()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let warning = if upgrade {
                "\nUpgrade to format 15. Older versions cannot open the project. Reference files are omitted from future snapshots and pushes."
            } else {
                ""
            };
            (
                if before.is_some() {
                    "Replace"
                } else {
                    "Import"
                },
                format!(
                    "{} · {} cues\n{preview}\nThe text enters History and project archives.{warning}",
                    t.title,
                    t.cues.len()
                ),
            )
        } else {
            ("Remove","Keep observations. To recover the transcript, select the earlier revision in History and choose Open as a copy…".into())
        };
        let pending = Rc::new(std::cell::Cell::new(false));
        w.open_alert_dialog(cx, move |a, _, _| {
            let alive = Rc::downgrade(&pending);
            let closing = pending.clone();
            let (view, ws, before, next) = (view.clone(), ws.clone(), before.clone(), next.clone());
            a.confirm()
                .title(format!("{action} transcript?"))
                .description(detail.clone())
                .ok_text(action)
                .on_close(move |_, _, _| closing.set(false))
                .on_ok(move |_, w, cx| {
                    ws.update(cx, |ws, cx| {
                        if next.is_none() {
                            return match change(ws, &view, generation, before.as_deref(), None, cx)
                            {
                                Ok(()) => true,
                                Err(e) => {
                                    ws.report(e.into(), cx);
                                    false
                                }
                            };
                        }
                        if alive.upgrade().is_none_or(|p| p.replace(true)) {
                            return false;
                        }
                        let task = marks::recording_check(view.clone(), generation)(cx);
                        let (view, before, next, alive) =
                            (view.clone(), before.clone(), next.clone(), alive.clone());
                        cx.spawn_in(w, async move |ws, cx| {
                            let result = task.await;
                            let Some(pending) = alive.upgrade() else {
                                return;
                            };
                            if !pending.replace(false) {
                                return;
                            }
                            ws.update_in(cx, |ws, w, cx| {
                                match result.and_then(|()| {
                                    change(
                                        ws,
                                        &view,
                                        generation,
                                        before.as_deref(),
                                        next.as_deref(),
                                        cx,
                                    )
                                }) {
                                    Ok(()) => w.close_dialog(cx),
                                    Err(e) => ws.report(e.into(), cx),
                                }
                            })
                            .ok();
                        })
                        .detach();
                        false
                    })
                    .unwrap_or(true)
                })
        });
    }
}
fn change(
    ws: &mut Workspace,
    view: &WeakEntity<ResearchView>,
    generation: Uuid,
    before: Option<&Saved>,
    next: Option<&Transcript>,
    cx: &mut Context<Workspace>,
) -> Result<(), String> {
    let hash = if let Some(t) = next {
        let (hash, duration) = verified(view, generation, cx)?;
        t.check(&hash, duration).map_err(|e| e.to_string())?;
        hash
    } else {
        before
            .ok_or("Missing transcript.")?
            .transcript
            .digest
            .clone()
    };
    let id = checkpoint(ws, view, true, cx)?;
    if before.is_some() {
        media::require_checkpoint(ws.root(), id, Some(&hash)).map_err(|e| e.to_string())?;
    }
    transcript::change(ws.root(), id, &hash, before, next).map_err(|e| e.to_string())?;
    view.update(cx, |v, cx| {
        if let Some(p) = &mut v.player {
            p.request = Uuid::new_v4();
            p.text = None;
            p.line = None;
            p.subtitle = None;
            p.message = None;
            p.editions.retain(|h| h != &hash);
            if next.is_some() {
                p.editions.push(hash.clone());
                v.load_transcript(hash, None, cx);
            }
            cx.notify()
        }
    })
    .map_err(|e| e.to_string())?;
    ws.commit(Some("Updated recording transcript".into()), cx);
    Ok(())
}
