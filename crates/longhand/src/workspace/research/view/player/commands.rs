//! Shared dispatch from the draft, menu and binding editor.
use super::*;
actions!(
    workspace,
    [
        PlayRecording,
        RecordingBack,
        RecordingForward,
        RecordingObservation,
        RecordingStart,
        RecordingEnd,
        RecordingReplay,
        RecordingLoop
    ]
);

impl Workspace {
    fn recording(&self, cx: &App) -> Option<Entity<ResearchView>> {
        self.panes().find_map(|pane| {
            let Doc::Research(v) = &pane.open.as_ref()?.doc else {
                return None;
            };
            v.read(cx).player.is_some().then(|| v.clone())
        })
    }
    pub(in crate::workspace) fn recording_target(
        &self,
        name: &str,
        cx: &App,
    ) -> Option<(String, Uuid, Option<&'static str>)> {
        let key = match name {
            "workspace::PlayRecording" => "space",
            "workspace::RecordingBack" => "left",
            "workspace::RecordingForward" => "right",
            "workspace::RecordingObservation" => "a",
            "workspace::RecordingStart" => "i",
            "workspace::RecordingEnd" => "o",
            "workspace::RecordingReplay" => "replay",
            "workspace::RecordingLoop" => "loop",
            _ => return None,
        };
        let Some(view) = self.recording(cx) else {
            return Some((String::new(), Uuid::nil(), Some("with a recording open")));
        };
        let v = view.read(cx);
        let p = v.player.as_ref()?;
        let reason = if !p.state().is_some_and(|s| s.ready()) {
            Some("with a loaded recording")
        } else if matches!(key, "a" | "i" | "o") && p.state().and_then(|s| s.capture()).is_none() {
            Some("after seeking finishes")
        } else if key == "o" && p.start.is_none() {
            Some("after Start range")
        } else if matches!(key, "loop" | "replay")
            && p.range().is_none_or(|(a, b)| key == "loop" && b - a < 500)
        {
            Some("with a playable range selected")
        } else {
            None
        };
        Some((v.path.clone(), p.generation, reason))
    }
    pub(in crate::workspace) fn recording_actions(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_action(
            cx.listener(|ws, _: &PlayRecording, w, cx| ws.recording_command("space", w, cx)),
        )
        .on_action(cx.listener(|ws, _: &RecordingBack, w, cx| ws.recording_command("left", w, cx)))
        .on_action(
            cx.listener(|ws, _: &RecordingForward, w, cx| ws.recording_command("right", w, cx)),
        )
        .on_action(
            cx.listener(|ws, _: &RecordingObservation, w, cx| ws.recording_command("a", w, cx)),
        )
        .on_action(cx.listener(|ws, _: &RecordingStart, w, cx| ws.recording_command("i", w, cx)))
        .on_action(cx.listener(|ws, _: &RecordingEnd, w, cx| ws.recording_command("o", w, cx)))
        .on_action(
            cx.listener(|ws, _: &RecordingReplay, w, cx| ws.recording_command("replay", w, cx)),
        )
        .on_action(cx.listener(|ws, _: &RecordingLoop, w, cx| ws.recording_command("loop", w, cx)))
    }
    fn recording_command(&self, k: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(v) = self.recording(cx) {
            let view = v.downgrade();
            let Some(player) = &v.read(cx).player else {
                return;
            };
            let generation = player.generation;
            let captured = player.state().and_then(|s| s.capture());
            window.defer(cx, move |w, cx| {
                view.update(cx, |v, cx| {
                    if v.player
                        .as_ref()
                        .is_some_and(|p| p.generation == generation)
                    {
                        v.transport_at(k, captured, w, cx);
                    }
                })
                .ok();
            });
        }
    }
}
impl ResearchView {
    pub(in crate::workspace::research::view) fn player_key(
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
}
