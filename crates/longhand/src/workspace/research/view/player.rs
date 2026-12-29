//! File-pane playback, keyboard commands and device-local resume.
use super::*;
use crate::{
    picker::{Picker, PickerItem},
    playback::{self, Resume, Session},
};
use gpui_kit::component::{Disableable as _, WindowExt as _, scroll::ScrollableElement as _};
use longhand_core::research::media::{
    self, Marks, Observation, parse_time, time,
    transcript::{self, Saved, Transcript},
};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
mod commands;
mod marks;
mod surface;
mod transcripts;
#[cfg(all(test, target_os = "linux"))]
mod tests;

pub(super) struct Player {
    request: Uuid,
    session: Option<Session>,
    generation: Uuid,
    frame: Option<Arc<RenderImage>>,
    original_size: bool,
    timer: Option<Task<()>>,
    seen: Rc<std::cell::Cell<Instant>>,
    marks: Result<Marks, String>,
    selected: Option<String>,
    pending_mark: Option<(String, u64)>,
    start: Option<u64>,
    message: Option<String>,
    editions: Vec<String>,
    text: Option<Arc<Saved>>,
    line: Option<usize>,
    subtitle: Option<usize>,
    drag: Option<(u64, u64, bool)>,
    bar: Rc<std::cell::Cell<Bounds<Pixels>>>,
    verified: Option<String>,
    resume: Option<u64>,
    saved: Instant,
    playing: bool,
    loaded: bool,
}
impl Player {
    pub(super) fn new(
        path: &str,
        id: Option<Uuid>,
        index: &Index,
        root: &std::path::Path,
    ) -> Option<Self> {
        if !media::supported(path) {
            return None;
        }
        let marks = id
            .map(|i| Marks::read(index, i))
            .transpose()
            .map(Option::unwrap_or_default)
            .map_err(|e| e.to_string());
        let editions = id.map(|i| transcript::editions(root, i)).transpose();
        let message = editions.as_ref().err().map(ToString::to_string);
        Some(Self {
            request: Uuid::new_v4(),
            session: None,
            generation: Uuid::new_v4(),
            frame: None,
            original_size: false,
            timer: None,
            seen: Rc::new(std::cell::Cell::new(Instant::now())),
            marks,
            selected: None,
            pending_mark: None,
            start: None,
            message,
            editions: editions.ok().flatten().unwrap_or_default(),
            text: None,
            line: None,
            subtitle: None,
            drag: None,
            bar: Default::default(),
            verified: None,
            resume: None,
            saved: Instant::now(),
            playing: false,
            loaded: false,
        })
    }
    fn state(&self) -> Option<std::sync::MutexGuard<'_, playback::State>> {
        self.session.as_ref().map(Session::state)
    }
    fn current(&self) -> Option<&Observation> {
        self.marks
            .as_ref()
            .ok()?
            .observations
            .iter()
            .find(|m| Some(&m.id) == self.selected.as_ref())
    }
    fn range(&self) -> Option<(u64, u64)> {
        let s = self.state()?;
        self.range_from(Some(&s))
    }
    fn range_from(&self, s: Option<&playback::State>) -> Option<(u64, u64)> {
        let m = self.current()?;
        let s = s?;
        (s.ready() && m.matches(s.digest.as_deref()?, s.duration))
            .then_some((m.start_ms, m.end_ms?))
    }
    fn pause(&self) {
        if let Some(mut s) = self.state()
            && s.playing()
        {
            let at = s.position();
            s.seek(at, false)
        }
    }
}
fn key(id: Option<Uuid>, path: &str, hash: &str) -> String {
    format!(
        "recording-{}-{hash}",
        id.map_or_else(|| path.to_owned(), |id| id.to_string())
    )
}

impl ResearchView {
    #[cfg(all(test, target_os = "linux"))]
    pub(in crate::workspace) fn fixture_clock(&mut self, ms: u64, cx: &mut Context<Self>) {
        let p = self.player.as_mut().expect("recording view");
        assert!(p.session.is_none());
        p.session = Some(Session::fixture(&self.root, &self.path, ms));
        self.tick(cx);
        cx.notify();
    }
    pub(super) fn release_video(&mut self, cx: &mut App) {
        if let Some(p) = &mut self.player
            && let Some(old) = p.frame.take()
        {
            cx.drop_image(old, None)
        }
    }
    pub(super) fn remember_player(
        &self,
        states: &mut std::collections::BTreeMap<String, toml::Table>,
    ) {
        if let Some(p) = &self.player
            && let Some(s) = p.state()
            && s.ready()
            && let Some(hash) = &s.digest
            && p.verified.as_ref() == Some(hash)
            && let Ok(table) = toml::Table::try_from(s.resume())
        {
            states.insert(key(self.identity, &self.path, hash), table);
        }
    }
    pub(super) fn load_recording(&mut self, retry: bool, cx: &mut Context<Self>) {
        let Some(p) = &mut self.player else { return };
        if p.session.is_some() && !retry {
            return;
        }
        if let Some(old) = p.frame.take() {
            cx.drop_image(old, None)
        }
        p.generation = Uuid::new_v4();
        p.loaded = false;
        p.request = Uuid::new_v4();
        p.session = Some(Session::start(
            self.root.clone(),
            self.path.clone(),
            self.recording_slot.clone(),
        ));
        p.drag = None;
        p.start = None;
        p.verified = None;
        p.message = None;
        p.resume = None;
        p.subtitle = None;
        let workspace = self.workspace.clone();
        p.timer = Some(cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
                let Ok((save, done)) = view.update(cx, |v, cx| v.tick(cx)) else {
                    break;
                };
                if save {
                    workspace.update(cx, |ws, cx| ws.persist_ui_state(cx)).ok();
                }
                if done {
                    break;
                }
            }
        }));
        cx.notify()
    }
    fn tick(&mut self, cx: &mut Context<Self>) -> (bool, bool) {
        let Some(p) = &mut self.player else {
            return (false, true);
        };
        let Some(session) = &p.session else {
            return (false, true);
        };
        let mut s = session.state();
        if s.source_failed {
            self.location = None;
            self.size = "File unavailable".into();
        } else if let Some(bytes) = s.source_size.take() {
            self.size = size_label(bytes);
            self.location = match self.linked {
                Some(id) => longhand_core::items::links::recorded_location(&self.root, id).ok(),
                None => Some(self.root.join(&self.path)),
            };
        }
        if s.error.is_some() {
            p.verified = None;
            cx.notify();
            return (false, true);
        }
        if !s.ready() {
            return (false, false);
        }
        let mut changed = !p.loaded;
        p.loaded = true;
        let mut load = None;
        if let Some(hash) = s.digest.clone()
            && p.verified.is_none()
        {
            let state = self
                .workspace
                .read_with(cx, |ws, _| {
                    ws.view_states
                        .get(&key(self.identity, &self.path, &hash))
                        .or_else(|| ws.view_states.get(&key(None, &self.path, &hash)))
                        .cloned()
                })
                .ok()
                .flatten();
            // Restoring a saved position can itself issue a seek.
            let pending = p.pending_mark.take().filter(|(_, seq)| *seq == s.command_sequence());
            if let Some(resume) = state.and_then(|t| Resume::deserialize(t).ok()) {
                p.resume = s.restore(resume);
            }
            if p.editions.contains(&hash) {
                load = Some(hash.clone())
            }
            if let Some((id, _)) = pending
                && p.selected.as_ref() == Some(&id)
                && let Some(m) = p.current()
                && m.matches(&hash, s.duration)
            {
                s.clear_range();
                s.seek(m.start_ms, false);
                p.resume = None;
            }
            p.verified = Some(hash);
            changed = true;
        }
        if let Some((w, h, data)) = s.frame.take()
            && let Some(rgba) = image::RgbaImage::from_raw(w, h, data)
        {
            let next = Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]));
            if let Some(old) = p.frame.replace(next) {
                cx.drop_image(old, None)
            }
            changed = true;
        }
        let playing = s.playing();
        let visible = p.seen.get().elapsed() < Duration::from_millis(500);
        if playing || visible {
            s.visible = visible;
        }
        let save =
            (p.playing && !playing) || playing && p.saved.elapsed() >= Duration::from_secs(5);
        if save {
            p.saved = Instant::now()
        }
        changed |= p.playing != playing || p.playing || s.warning.is_some();
        p.playing = playing;
        if let Some(w) = s.warning.take() {
            p.message = Some(w)
        }
        drop(s);
        if let Some(hash) = load {
            self.load_transcript(hash, None, cx)
        }
        if changed {
            cx.notify()
        }
        (save, false)
    }
    fn claim(&self, cx: &mut Context<Self>) {
        let me = cx.entity_id();
        self.workspace
            .read_with(cx, |ws, cx| {
                for pane in ws.panes() {
                    if let Some(Doc::Research(view)) = pane.open.as_ref().map(|o| &o.doc)
                        && view.entity_id() != me
                        && let Some(p) = &view.read(cx).player
                    {
                        p.pause()
                    }
                }
            })
            .ok();
    }
    pub(super) fn player_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.focus.is_focused(window) || e.keystroke.modifiers.modified() {
            return;
        }
        let key = e.keystroke.key.as_str();
        if matches!(
            key,
            "space" | "left" | "right" | "home" | "end" | "g" | "m" | "a" | "i" | "o" | "escape"
        ) {
            self.transport(key, window, cx);
            cx.stop_propagation();
        }
    }
    fn transport(&mut self, k: &str, window: &mut Window, cx: &mut Context<Self>) {
        let captured = self
            .player
            .as_ref()
            .and_then(Player::state)
            .and_then(|s| s.capture());
        self.transport_at(k, captured, window, cx);
    }
    fn transport_at(
        &mut self,
        k: &str,
        captured: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(k, "a" | "o" | "i") && captured.is_none() {
            return;
        }
        if k == "copy" {
            if let Some(p) = &self.player
                && let Some(text) = p
                    .current()
                    .map(|m| m.text.clone())
                    .or_else(|| Some(p.text.as_ref()?.transcript.cues.get(p.line?)?.text.clone()))
            {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            return;
        }
        if k == "load" {
            return self.load_recording(true, cx);
        }
        if k == "m" {
            return self.options(window, cx);
        }
        if k == "find" {
            return self.find_mark(window, cx);
        }
        if matches!(k, "a" | "o" | "edit" | "remove") {
            return self.mark_form(k, captured, window, cx);
        }
        if k == "g" || k == "volume" {
            return self.number(k == "volume", window, cx);
        }
        if k == "import" {
            return self.import_transcript(window, cx);
        }
        if k == "transcript" {
            return self.browse_text(window, cx);
        }
        if k == "forget" {
            return self.remove_text(window, cx);
        }
        if k == "speed" || k == "subtitles" {
            return self.choose_option(k == "speed", window, cx);
        }
        if matches!(k, "space" | "loop" | "replay")
            && self
                .player
                .as_ref()
                .and_then(Player::state)
                .is_some_and(|s| s.ready() && !s.playing())
        {
            self.claim(cx)
        }
        let Some(p) = &mut self.player else { return };
        let range = p.range();
        let Some(session) = &p.session else { return };
        let mut s = session.state();
        if !s.ready() {
            return;
        }
        let (at, play, duration) = (s.position(), s.playing(), s.duration);
        let volume = s.volume;
        match k {
            "quieter" => s.set_volume(volume.saturating_sub(5)),
            "louder" => s.set_volume(volume + 5),
            "size" => p.original_size = !p.original_size,
            "space" => s.seek(if at == duration { 0 } else { at }, !play),
            "left" => s.seek(at.saturating_sub(5000), play),
            "right" => s.seek(at.saturating_add(5000), play),
            "home" => s.seek(0, play),
            "end" => {
                let end = s.duration;
                s.seek(end, false)
            }
            "resume" => {
                if let Some(pos) = p.resume.take() {
                    s.seek(pos, false)
                }
            }
            "i" => p.start = captured,
            "cancel" => p.start = None,
            "escape" => {
                if let Some((_, old, was)) = p.drag.take() {
                    s.seek(old, was)
                } else {
                    p.start = None
                }
            }
            "loop" if s.looping() => {
                s.clear_range();
                s.seek(at, play)
            }
            "loop" | "replay" => {
                if let Some((start, end)) = range {
                    s.range(start, end, k == "loop")
                }
            }
            _ => return,
        }
        cx.notify();
    }
}

impl ResearchView {
    pub(in crate::workspace) fn related_selection(&self) -> Option<Uuid> {
        self.player
            .as_ref()
            .and_then(Player::current)
            .and_then(|m| Uuid::parse_str(&m.id).ok())
            .or_else(|| self.current().map(|d| d.id))
    }
    pub(in crate::workspace) fn show_related(
        &mut self,
        item: Uuid,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.identity != Some(item) {
            return false;
        }
        let Ok(index) = Index::read(&self.root) else {
            return false;
        };
        if let Some(p) = &mut self.player {
            let Ok(marks) = Marks::read(&index, item) else {
                return false;
            };
            let key = id.to_string();
            if !marks.observations.iter().any(|m| m.id == key) {
                return false;
            }
            p.marks = Ok(marks);
            p.selected = Some(key.clone());
            p.line = None;
            p.pending_mark = p.verified.is_none().then(|| {
                (key, p.state().map_or(0, |s| s.command_sequence()))
            });
            if let Some(mut s) = p.state()
                && let Some(m) = p.current()
                && s.digest
                    .as_deref()
                    .is_some_and(|hash| m.matches(hash, s.duration))
            {
                s.clear_range();
                s.seek(m.start_ms, false);
            }
            cx.notify();
        } else {
            let Ok(album) = Album::read(&index, item) else {
                return false;
            };
            if !album.details.iter().any(|d| d.id == id) {
                return false;
            }
            self.album = Ok(album);
            self.pending_detail = self.image.is_none().then_some(id);
            self.reveal_detail(Some(id), cx);
        }
        true
    }
}
