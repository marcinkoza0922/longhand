//! Transport, seek gesture and recording options.
use super::*;
use gpui_kit::assets::IconName;
use longhand_core::num::LossyFrom as _;

fn percent(at: u64, total: u64) -> f32 {
    f32::lossy_from(at) / f32::lossy_from(total.max(1))
}
fn destination(p: &Player, x: Pixels, total: u64) -> u64 {
    let b = p.bar.get();
    let fraction = ((x - b.origin.x) / b.size.width).clamp(0., 1.);
    u64::lossy_from(f64::from(fraction) * f64::lossy_from(total)).min(total)
}

impl ResearchView {
    fn glyph(key: &'static str, icon: IconName, hint: &'static str, cx: &Context<Self>) -> Button {
        Button::new(key)
            .debug_selector(move || format!("recording-{key}"))
            .small()
            .icon(icon)
            .tooltip(hint)
            .on_click(cx.listener(move |v, _, window, cx| v.transport(key, window, cx)))
    }
    fn control(key: &'static str, label: impl Into<SharedString>, cx: &Context<Self>) -> Button {
        Button::new(key)
            .debug_selector(move || format!("recording-{key}"))
            .small()
            .label(label)
            .on_click(cx.listener(move |v, _, window, cx| v.transport(key, window, cx)))
    }
    pub(in crate::workspace::research::view) fn player_surface(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(p) = &self.player else {
            return div().into_any_element();
        };
        p.seen.set(Instant::now());
        let state = p.state();
        let s = state.as_deref();
        let ready = s.is_some_and(playback::State::ready);
        let playing = s.is_some_and(playback::State::playing);
        let muted = cx.theme().muted_foreground;
        let mut content = v_flex().gap_2().min_w_0().min_h_full().text_sm();
        if let Some(frame) = &p.frame {
            let native = frame
                .size(0)
                .map(|d| px(f32::lossy_from(u32::from(d)) / window.scale_factor()));
            let picture = div()
                .id("video-picture")
                .debug_selector(|| "video-picture".into())
                .relative()
                .size_full()
                .when(p.original_size, |el| {
                    el.max_w(native.width).max_h(native.height)
                })
                .child(
                    img(frame.clone())
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
                .when(ready, |el| {
                    el.on_click(cx.listener(|v, _, window, cx| {
                        v.focus.focus(window, cx);
                        v.transport("space", window, cx);
                    }))
                })
                .when(ready && !playing, |el| {
                    el.child(
                        h_flex().absolute().inset_0().justify_center().child(
                            div()
                                .debug_selector(|| "video-play-overlay".into())
                                .rounded_full()
                                .bg(rgba(0x00000070))
                                .p_2()
                                .child(
                                    component::Icon::new(IconName::Play)
                                        .size(px(56.))
                                        .text_color(rgba(0xffffffcc)),
                                ),
                        ),
                    )
                });
            content = content.child(
                div().relative().flex_1().min_h_16().child(
                    h_flex()
                        .absolute()
                        .inset_0()
                        .justify_center()
                        .child(picture),
                ),
            );
        }
        let mut row = h_flex().justify_center().gap_1().flex_wrap();
        if let Some(s) = s.filter(|s| s.ready()) {
            let at = p.drag.map_or_else(|| s.position(), |drag| drag.0);
            let caption = p.subtitle.and_then(|ix| {
                if ix == usize::MAX {
                    p.text
                        .as_ref()
                        .filter(|t| Some(&t.transcript.digest) == s.digest.as_ref())
                        .map(|t| t.transcript.subtitle(at))
                } else {
                    s.cues
                        .get(ix)?
                        .as_ref()
                        .filter(|(end, _)| *end > at)
                        .map(|(_, text)| text.clone())
                }
            });
            if let Some(text) = caption.filter(|s| !s.is_empty()) {
                content = content.child(
                    div()
                        .bg(cx.theme().foreground)
                        .text_color(cx.theme().background)
                        .p_2()
                        .child(text),
                );
            }
            let bar = p.bar.clone();
            content = content.child(
                div()
                    .id("seek-bar")
                    .w_full()
                    .h_5()
                    .relative()
                    .flex()
                    .items_center()
                    .child(
                        canvas(move |b, _, _| bar.set(b), |_, _, _, _| {})
                            .absolute()
                            .inset_0(),
                    )
                    .child(
                        div().w_full().h_1().bg(cx.theme().border).child(
                            div()
                                .h_full()
                                .bg(cx.theme().primary)
                                .w(relative(percent(at, s.duration))),
                        ),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|v, e: &MouseDownEvent, w, cx| {
                            v.focus.focus(w, cx);
                            if let Some(p) = &mut v.player
                                && let Some(session) = &p.session
                            {
                                let mut s = session.state();
                                let old = s.position();
                                p.drag = Some((
                                    destination(p, e.position.x, s.duration),
                                    old,
                                    s.playing(),
                                ));
                                s.seek(old, false);
                                cx.notify()
                            }
                        }),
                    )
                    .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, _, cx| {
                        if let Some(p) = &mut v.player
                            && let Some((_, old, was)) = p.drag
                            && let Some(session) = &p.session
                        {
                            p.drag = Some((
                                destination(p, e.position.x, session.state().duration),
                                old,
                                was,
                            ));
                            cx.notify()
                        }
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_drag))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_drag)),
            );
            let (icon, hint) = if playing {
                (IconName::Pause, "Pause (Space)")
            } else if at == s.duration {
                (IconName::RotateCcw, "Replay (Space)")
            } else {
                (IconName::Play, "Play (Space)")
            };
            content = content.child(
                h_flex()
                    .justify_center()
                    .gap_1()
                    .child(Self::glyph("left", IconName::Rewind, "Back 5 s (←)", cx))
                    .child(Self::glyph("space", icon, hint, cx))
                    .child(Self::glyph(
                        "right",
                        IconName::FastForward,
                        "Forward 5 s (→)",
                        cx,
                    )),
            );
            row = row
                .child(
                    Self::control("g", time(at), cx)
                        .ghost()
                        .tooltip("Go to time… (G)"),
                )
                .child(
                    div()
                        .text_color(muted)
                        .child(format!("/ {}", time(s.duration))),
                );
            row = if s.has_audio {
                row.child(
                    h_flex()
                        .gap_1()
                        .child(
                            Self::glyph("quieter", IconName::Minus, "Decrease volume", cx)
                                .ghost()
                                .disabled(s.volume == 0),
                        )
                        .child(
                            Self::control("volume", format!("Volume {}%", s.volume), cx)
                                .ghost()
                                .tooltip("Set volume…"),
                        )
                        .child(
                            Self::glyph("louder", IconName::Plus, "Increase volume", cx)
                                .ghost()
                                .disabled(s.volume == 100),
                        ),
                )
            } else {
                row.child(div().text_color(muted).child("No playable audio track"))
            };
            if s.digest.is_none() {
                content = content.child("Checking recording…")
            }
            if let Some(pos) = p.resume {
                row = row.child(Self::control(
                    "resume",
                    format!("Resume at {}", time(pos)),
                    cx,
                ))
            }
            if s.rate() != 100 {
                row = row.child(format!("{}×", f32::from(s.rate()) / 100.))
            }
        } else if let Some(e) = s.and_then(|s| s.error.as_ref()) {
            content = content.child(div().text_color(cx.theme().danger).child(e.clone()));
            row = row.child(Self::control("load", "Retry", cx));
        } else if s.is_some() {
            content = content.child("Loading recording…")
        } else if self.location.is_some() {
            row = row.child(Self::control("load", "Load recording", cx))
        }
        if self.location.is_none()
            && self.linked.is_none()
            && let Some(id) = self.identity
        {
            let ws = self.workspace.clone();
            row = row.child(
                Button::new("locate-recording")
                    .small()
                    .label("Locate…")
                    .on_click(move |_, w, cx| {
                        ws.update(cx, |ws, cx| ws.locate_attachment(id, w, cx)).ok();
                    }),
            );
        }
        if ready || p.current().is_some() || p.text.is_some() {
            row = row.child(Self::control("m", "More…", cx))
        }
        content = content.child(row);
        let mut details = h_flex().justify_center().gap_2().flex_wrap();
        if let Some(start) = p.start {
            details = details
                .child(time(start))
                .child(Self::control("o", "End range…", cx))
                .child(Self::control("cancel", "Cancel range", cx))
        }
        if p.marks.as_ref().is_ok_and(|m| !m.observations.is_empty()) {
            details = details.child(Self::control("find", "Observations…", cx))
        }
        if !p.editions.is_empty() {
            details = details.child(Self::control("transcript", "Transcript…", cx))
        }
        if let Some(mark) = p.current() {
            if let Some((start, end)) = p.range_from(s) {
                details = details
                    .child(Self::control("replay", "Replay range", cx))
                    .child(
                        Self::control(
                            "loop",
                            if s.is_some_and(playback::State::looping) {
                                "Stop loop"
                            } else {
                                "Loop range"
                            },
                            cx,
                        )
                        .disabled(end - start < 500),
                    );
            }
            let version = if s.is_some_and(|s| s.digest.as_ref() == Some(&mark.digest)) {
                ""
            } else {
                "Other versions · "
            };
            content = content.child(format!("{version}{}  {}", mark.label(), mark.text));
        }
        if let Some(c) = p.line.and_then(|i| p.text.as_ref()?.transcript.cues.get(i)) {
            content = content.child(format!("{}  {}", time(c.start_ms), c.text))
        }
        content = content.child(details);
        if p.current().is_some() || p.line.is_some() {
            content = content.child(Self::control("copy", "Copy text", cx).ghost())
        }
        if let Some(e) = p.message.as_ref().or_else(|| p.marks.as_ref().err()) {
            content = content.child(div().text_color(cx.theme().danger).child(e.clone()))
        }
        div()
            .id("recording")
            .debug_selector(|| "recording-surface".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .child(content)
            .into_any_element()
    }
    fn finish_drag(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.player
            && let Some((_, _, was)) = p.drag.take()
            && let Some(session) = &p.session
        {
            let mut s = session.state();
            let at = destination(p, e.position.x, s.duration);
            s.seek(at, was);
            cx.notify();
        }
    }
    pub(super) fn options(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.player else { return };
        let mut options = vec![];
        if let Some(s) = p.state().filter(|s| s.ready()) {
            options.push(("Go to time…", "g"));
            if s.has_audio {
                options.push(("Volume…", "volume"));
            }
            options.push(("Speed…", "speed"));
            if p.frame.is_some() {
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
