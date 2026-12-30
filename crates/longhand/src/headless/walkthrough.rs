//! A persistent, screenshot-only input session for `cargo xtask ux`.
//! Keep observations in a separate file so the tester never needs a view id.

use std::env;
use std::fs::File;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, bail, ensure};
use gpui::{
    AnyWindowHandle, HeadlessAppContext, InputEvent, Keystroke, MouseButton, OperatingSystem, ScrollDelta, ScrollEvent,
    point, px,
};
use serde_json::json;

use crate::app::LonghandApp;
use crate::config::Config;
use crate::env_keys::Step;

enum Action {
    Input(Vec<Step>),
    Scroll(ScrollEvent),
    Wait(u64),
    Note,
    Finish,
}

fn parse(line: &str, mouse: bool, held: bool) -> Result<Action> {
    let (verb, args) = line.split_once(' ').unwrap_or((line, ""));
    let words = || args.split_whitespace();
    match verb {
        "key" | "text" => {
            ensure!(!mouse, "mouse only");
            ensure!(
                !args.is_empty() && args.chars().count() <= 500,
                "expected 1–500 characters"
            );
            let key = |s: &str| Keystroke::parse_with_os(s, OperatingSystem::Linux).map(Step::Key);
            let steps = if verb == "text" {
                args.chars()
                    .map(|ch| key(&ch.to_string()))
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                words().map(key).collect::<Result<Vec<_>, _>>()?
            };
            ensure!(!steps.is_empty(), "expected keys");
            Ok(Action::Input(steps))
        }
        "move" | "press" | "release" | "click" | "right-click" | "scroll" => {
            ensure!(mouse, "keyboard only");
            let mut numbers = words().map(str::parse::<i16>);
            let x = numbers.next().ok_or_else(|| anyhow::anyhow!("missing X"))??;
            let y = numbers.next().ok_or_else(|| anyhow::anyhow!("missing Y"))??;
            let pos = point(px(f32::from(x)), px(f32::from(y)));
            let left = MouseButton::Left;
            ensure!(
                !held || matches!(verb, "move" | "release"),
                "release the held button first"
            );
            let action = match verb {
                "move" => Action::Input(vec![Step::Move(pos)]),
                "press" => Action::Input(vec![Step::Move(pos), Step::Press(pos, left)]),
                "release" => {
                    ensure!(held, "no button held");
                    Action::Input(vec![Step::Move(pos), Step::Release(pos)])
                }
                "scroll" => {
                    let lines = numbers.next().ok_or_else(|| anyhow::anyhow!("missing line count"))??;
                    Action::Scroll(ScrollEvent {
                        position: pos,
                        delta: ScrollDelta::Lines(point(0., f32::from(lines))),
                        ..Default::default()
                    })
                }
                _ => {
                    let button = if verb == "click" { left } else { MouseButton::Right };
                    Action::Input(vec![Step::Click(pos, button)])
                }
            };
            ensure!(numbers.next().is_none(), "too many arguments");
            Ok(action)
        }
        "wait" => {
            let ms = args.parse()?;
            ensure!((1..=10000).contains(&ms), "wait takes 1–10000 milliseconds");
            Ok(Action::Wait(ms))
        }
        "expect" | "note" | "detour" | "miss" | "recover" => {
            ensure!(!args.trim().is_empty(), "include a description");
            Ok(Action::Note)
        }
        "done" | "stuck" => Ok(Action::Finish),
        _ => bail!("unknown input {verb:?}"),
    }
}

struct Session {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    held: Option<MouseButton>,
    frames: PathBuf,
    log: File,
    frame: usize,
}

impl Session {
    fn wait(&mut self, ms: u64) -> Result<()> {
        super::advance(&mut self.cx, self.window, Duration::from_millis(ms), false)
    }

    fn step(&mut self, step: Step) -> Result<()> {
        self.cx
            .update_window(self.window, |_, window, cx| step.run(&mut self.held, window, cx))?;
        self.wait(60)
    }

    fn record(&mut self, line: &str, action: Action) -> Result<()> {
        let mut count = 0;
        let note = matches!(action, Action::Note);
        match action {
            Action::Input(steps) => {
                count = steps.len();
                for step in steps {
                    self.step(step)?;
                }
                self.wait(120)?;
            }
            Action::Scroll(scroll) => {
                count = 1;
                self.step(Step::Move(scroll.position))?;
                self.cx.update_window(self.window, |_, window, cx| {
                    window.dispatch_event(scroll.to_platform_input(), cx)
                })?;
                self.wait(180)?;
            }
            Action::Wait(ms) => self.wait(ms)?,
            Action::Finish => self.wait(1400)?, // Include ordinary prose autosave.
            Action::Note => {}
        }
        let frame = if note {
            None
        } else {
            let name = format!("{:04}.png", self.frame);
            super::capture(&mut self.cx, self.window, &self.frames.join(&name))?;
            self.frame += 1;
            Some(name)
        };
        let (state, preset) = self.cx.update_window(self.window, |root, window, cx| {
            let dialog = gpui_kit::component::WindowExt::has_active_dialog(window, cx);
            let root = root.downcast::<gpui_kit::base::Root>().expect("headless root");
            let app = root
                .read(cx)
                .view()
                .clone()
                .downcast::<LonghandApp>()
                .expect("Longhand root view");
            (
                app.read(cx).walkthrough_state(dialog, window, cx),
                cx.global::<Config>().keymap.preset.key(),
            )
        })?;
        let record = json!({"line": line, "frame": frame, "inputs": count, "state": state, "preset": preset});
        writeln!(self.log, "{record}")?;
        if let Some(name) = frame {
            println!("frame {}", self.frames.join(name).display());
        } else {
            println!("recorded");
        }
        io::stdout().flush()?;
        Ok(())
    }
}

#[test]
#[ignore = "interactive UI driver started by cargo xtask ux"]
fn run() -> Result<()> {
    let dir = PathBuf::from(env::var_os("LONGHAND_UX").expect("xtask sets LONGHAND_UX"));
    let mouse = env::var("LONGHAND_UX_PROFILE")? == "mouse";
    let (cx, window) = super::launch();
    let mut session = Session {
        cx,
        window,
        held: None,
        frames: dir.join("frames"),
        log: File::create_new(dir.join("trace.jsonl"))?,
        frame: 0,
    };
    session.record("", Action::Wait(2000))?;
    for input in io::stdin().lock().lines() {
        let line = input?;
        if line.trim().is_empty() {
            continue;
        }
        match parse(&line, mouse, session.held.is_some()) {
            Ok(action) => {
                let finish = matches!(action, Action::Finish);
                session.record(&line, action)?;
                if finish {
                    return Ok(());
                }
            }
            Err(error) if env::var_os("LONGHAND_UX_SCRIPT").is_some() => return Err(error),
            Err(error) => {
                println!("rejected: {error}");
                io::stdout().flush()?;
            }
        }
    }
    session.record("incomplete", Action::Finish)
}

#[test]
fn input_profiles_and_drag_state_are_enforced_before_dispatch() {
    for input in ["key ctrl-w v", "text Hello there", "key :"] {
        assert!(parse(input, true, false).is_err());
        assert!(parse(input, false, false).is_ok());
    }
    for input in ["click 1 2", "move 3 4", "press 1 2", "scroll 5 6 -2", "right-click 1 2"] {
        assert!(parse(input, false, false).is_err());
        assert!(parse(input, true, false).is_ok());
    }
    assert!(parse("release 1 2", true, false).is_err());
    assert!(parse("release 1 2", true, true).is_ok());
    assert!(parse("press 1 2", true, true).is_err());
    for invalid in ["wait 999999", "click NaN 1", "click 1 2 enter", "key", "expect"] {
        assert!(parse(invalid, true, false).is_err());
    }
}
