//! Recording menus and input dialogs.
use super::*;
impl ResearchView {
    pub(super) fn options(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return };
        let mut options = vec![];
        if let Some(s) = p.state().filter(|s| s.ready()) {
            options.push(("Go to time…", "g"));
            if s.has_audio {
                options.push(("Volume…", "volume"));
            }
            options.push(("Speed…", "speed"));
            if !s.has_video {
                options.push((
                    if self.visualizer(cx) {
                        "Hide visualizer"
                    } else {
                        "Show visualizer"
                    },
                    "visualizer",
                ));
            } else if p.frame.is_some() {
                options.push((
                    if p.original_size {
                        "Fit video to pane"
                    } else {
                        "Original video size"
                    },
                    "size",
                ));
            }
            if !s.labels.is_empty() || p.text.is_some() {
                options.push(("Subtitles…", "subtitles"))
            }
            if p.marks.is_ok() {
                options.push(("Add observation…", "a"));
                if p.start.is_some() {
                    options.extend([("End range…", "o"), ("Cancel range", "cancel")])
                } else {
                    options.push(("Start range", "i"))
                }
            }
            if s.digest.is_some() {
                options.push(("Import transcript…", "import"))
            }
        }
        if p.current().is_some() {
            options.extend([
                ("Edit observation…", "edit"),
                ("Remove observation…", "remove"),
            ])
        }
        if p.text.is_some() {
            options.push(("Remove transcript…", "forget"))
        }
        let view = cx.entity().downgrade();
        Picker::open(
            "Recording actions",
            options
                .iter()
                .map(|(name, k)| {
                    PickerItem::new(*name).detail(if k.len() == 1 {
                        k.to_uppercase()
                    } else {
                        String::new()
                    })
                })
                .collect(),
            move |i, w, cx| {
                if let Some((_, key)) = options.get(i) {
                    view.update(cx, |v, cx| v.transport(key, w, cx)).ok();
                }
            },
            window,
            cx,
        );
    }
    pub(super) fn choose_option(&self, speed: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return };
        let Some(s) = p.state() else { return };
        let mut items = vec![];
        if speed {
            items.extend(
                playback::RATES.map(|n| PickerItem::new(format!("{}×", f32::from(n) / 100.))),
            )
        } else {
            items.push(PickerItem::new("Off"));
            items.extend(s.labels.iter().cloned().map(PickerItem::new));
            if let Some(t) = &p.text
                && Some(&t.transcript.digest) == s.digest.as_ref()
            {
                items.push(PickerItem::new(t.transcript.title.clone()))
            }
        }
        let count = s.labels.len();
        let view = cx.entity().downgrade();
        Picker::open(
            if speed { "Speed" } else { "Subtitles" },
            items,
            move |i, _, cx| {
                view.update(cx, |v, cx| {
                    if let Some(p) = &mut v.player {
                        if speed {
                            if let Some(rate) = playback::RATES.get(i)
                                && let Some(mut s) = p.state()
                            {
                                s.speed(*rate)
                            }
                        } else {
                            p.subtitle = if i > count {
                                Some(usize::MAX)
                            } else {
                                i.checked_sub(1)
                            }
                        }
                        cx.notify()
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }
    pub(super) fn number(&self, volume: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.player.as_ref().and_then(Player::state) else {
            return;
        };
        let (title, detail, value) = if volume {
            ("Volume", "Volume (%) *", s.volume.to_string())
        } else {
            ("Go to time", "Time *", time(s.position()))
        };
        let view = cx.entity().downgrade();
        self.workspace
            .update(cx, |ws, cx| {
                ws.prompt(
                    title,
                    detail,
                    value,
                    "Apply",
                    move |_, value, _, cx| {
                        view.update(cx, |v, cx| {
                            let mut s = v
                                .player
                                .as_ref()
                                .and_then(Player::state)
                                .ok_or("Recording closed.")?;
                            if volume {
                                let volume = value
                                    .trim()
                                    .parse::<u8>()
                                    .ok()
                                    .filter(|n| *n <= 100)
                                    .ok_or("Enter a percentage from 0 to 100.")?;
                                s.set_volume(volume);
                            } else {
                                let at = parse_time(&value, s.duration)
                                    .ok_or("Enter a time within the recording.")?;
                                let play = s.playing();
                                s.seek(at, play)
                            }
                            cx.notify();
                            Ok(())
                        })
                        .map_err(|e| e.to_string())?
                    },
                    window,
                    cx,
                )
            })
            .ok();
    }
}
